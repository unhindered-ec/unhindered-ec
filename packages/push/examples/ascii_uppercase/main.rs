pub mod args;

use std::fmt::{Display, Formatter};

use clap::Parser;
use ec_core::{
    distributions::{collection::ConvertToCollectionDistribution, conversion::IntoDistribution},
    generation::Generation,
    individual::{ec::WithScorer, scorer::FnScorer},
    operator::{
        Composable,
        evolver::{Evolver, Serial},
        genome_extractor::GenomeExtractor,
        genome_scorer::GenomeScorer,
        mutator::Mutate,
        selector::{Select, Selector, best::Best, lexicase::Lexicase},
    },
    performance::{error_value::ErrorValue, test_results::TestResults},
};
use ec_linear::mutator::umad::Umad;
use miette::{IntoDiagnostic, ensure};
use push::{
    error::{IntoState, logging::PrintError},
    evaluation::{Case, Cases, WithTargetFn},
    genome::plushy::{GeneGenerator, Plushy},
    instruction::{
        CharInstruction, ExecInstruction, PushInstruction, with_input::WithInputInstruction,
    },
    push_vm::{HasStack, State, program::PushProgram, push_state::PushState, stack::StackError},
};
use rand::{Rng, RngExt, distr::Distribution, rng};
use strum::IntoEnumIterator;

use crate::args::CliArgs;

// An input for this problem is a single lowercase ASCII letter.
#[derive(Copy, Clone)]
struct Input(char);

impl Input {
    const fn ascii_uppercase(self) -> Output {
        Output(self.0.to_ascii_uppercase())
    }
}

impl Display for Input {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "'{}'", self.0)
    }
}

struct RandomLowercaseLetter;

impl Distribution<Input> for RandomLowercaseLetter {
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Input {
        let byte = rng.random_range(b'a'..=b'z');
        Input(char::from(byte))
    }
}

// An output for this problem is a single uppercase ASCII letter.
#[derive(Copy, Clone)]
struct Output(char);

// This problem asks for a program that converts an input lowercase
// ASCII character into its uppercase equivalent. It exercises the
// character stack and the character instructions, in particular
// `CharInstruction::ToAsciiUppercase`.
fn main() -> miette::Result<()> {
    let CliArgs {
        run_model,
        population_size,
        max_initial_instructions,
        max_generations,
        num_training_cases,
        penalty_value,
        ..
    } = CliArgs::parse();

    let mut rng = rng();

    let training_cases = RandomLowercaseLetter
        .sample_iter(&mut rng)
        .take(num_training_cases)
        .with_target_fn(|input: &Input| input.ascii_uppercase());

    let scorer =
        FnScorer(|genome: &Plushy<_>| score_genome(genome, &training_cases, penalty_value));

    let lexicase = Lexicase::new(training_cases.len());

    let instruction_set = instructions().collect::<Vec<_>>();

    let gene_generator = GeneGenerator::with_uniform_close_probability(
        instruction_set.into_distribution().into_diagnostic()?,
    );

    let population: Vec<_> = gene_generator
        .to_collection(max_initial_instructions)
        .with_scorer(scorer)
        .into_collection(population_size)
        .sample(&mut rng);

    ensure!(
        !population.is_empty(),
        "An initial population is always required"
    );

    let best = Best.select(&population, &mut rng)?;
    println!("Best initial individual is {best}");

    let umad = Umad::new_with_balanced_deletion(0.1, &gene_generator);

    let make_new_individual = Select::new(lexicase)
        .then(GenomeExtractor)
        .then(Mutate::new(umad))
        .wrap::<GenomeScorer<_, _>>(scorer);

    let evolver = Serial::new(make_new_individual).or_parallel_if(run_model.is_parallel());

    let mut generation = (0, population);

    for generation_number in 0..max_generations {
        generation = evolver.evolve(generation, &mut rng)?;

        let best = Best.select(generation.population(), &mut rng)?;
        println!("Generation {generation_number:4} best is {best}");

        if best.test_results.total().is_some_and(|error| error == &0) {
            println!("SUCCESS");
            break;
        }
    }

    Ok(())
}

fn score_genome(
    genome: &Plushy<PushInstruction>,
    training_cases: &Cases<Input, Output>,
    penalty_value: i64,
) -> TestResults<ErrorValue<i64>> {
    let program = Vec::<PushProgram<_>>::from(genome.clone());
    training_cases
        .iter()
        .map(|&case: &Case<Input, Output>| run_case(case, &program, penalty_value))
        .collect()
}

fn run_case(
    Case {
        input,
        output: Output(expected),
    }: Case<Input, Output>,
    program: &[PushProgram<PushInstruction>],
    penalty_value: i64,
) -> i64 {
    let Ok(start_state) = build_state(program, input).print_error() else {
        // If we fail to correctly build the initial state (because, for
        // example, the initial program is longer than the maximum size
        // of the `exec` stack), then we just return the
        // `penalty_value`.
        return penalty_value;
    };

    let state = start_state
        .run_to_completion()
        // If running the program leads to a fatal error, then we print the error, and then extract
        // the state from the error, and compute the error using that state, i.e., the
        // values on the stacks when the error occurred.
        .print_error()
        .unwrap_or_else(IntoState::into_state);
    compute_error(&state, penalty_value, expected)
}

fn build_state(
    program: &[PushProgram<PushInstruction>],
    Input(c): Input,
) -> Result<PushState, StackError> {
    Ok(PushState::builder()
        .with_max_stack_size(1000)
        .with_program(program.to_vec())?
        .with_char_input("c", c)
        .with_instruction_step_limit(1_000)
        .build())
}

fn compute_error(final_state: &PushState, penalty_value: i64, expected: char) -> i64 {
    final_state
        .stack::<char>()
        .top()
        .map_or(penalty_value, |answer| {
            i64::from(u32::from(*answer).abs_diff(u32::from(expected)))
        })
}

fn instructions() -> impl Iterator<Item = PushInstruction> {
    let char_instructions = CharInstruction::iter().map(Into::into);
    let exec_instructions = ExecInstruction::iter().map(Into::into);
    let variables = WithInputInstruction::from("c").into();

    char_instructions
        .chain(exec_instructions)
        .chain(std::iter::once(variables))
}
