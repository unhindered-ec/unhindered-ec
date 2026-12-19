pub mod args;

use clap::Parser;
use ec_core::{
    distributions::{collection::ConvertToCollectionDistribution, conversion::IntoDistribution},
    generation::Generation,
    individual::{
        ec::{EcIndividual, WithScorer},
        scorer::FnScorer,
    },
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
        BoolInstruction, ExecInstruction, IntInstruction, PushInstruction,
        with_input::WithInputInstruction,
    },
    push_vm::{HasStack, State, program::PushProgram, push_state::PushState, stack::StackError},
};
use rand::{
    Rng,
    distr::{Distribution, Uniform},
    rng,
};
use strum::IntoEnumIterator;

use crate::args::CliArgs;

type Pop = Vec<EcIndividual<Plushy<PushInstruction>, TestResults<ErrorValue<i128>>>>;
type Gen = (usize, Pop);

#[derive(Copy, Clone)]
struct Input([i64; 3]);

#[derive(Copy, Clone)]
struct Output(i64);

impl Input {
    fn median(&self) -> Output {
        let &Self(mut input) = self;
        input.sort_unstable();
        Output(input[1])
    }
}

impl Distribution<Input> for Uniform<i64> {
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Input {
        Input(std::array::from_fn(|_| self.sample(rng)))
    }
}

// This is an implementation of the "median" problem from Tom Helmuth's
// software synthesis benchmark suite (PSB1):
//
// T. Helmuth and L. Spector. General Program Synthesis Benchmark Suite. In
// GECCO '15: Proceedings of the 17th annual conference on Genetic and
// evolutionary computation. July 2015. ACM.
//
// Problem Source: C. Le Goues et al., "The ManyBugs and IntroClass
// Benchmarks for Automated Repair of C Programs," in IEEE Transactions on
// Software Engineering, vol. 41, no. 12, pp. 1236-1256, Dec. 1 2015.
// doi: 10.1109/TSE.2015.2454513
//
// This problem is quite easy if you have both `Min` and `Max` instructions, but
// can be more difficult without those instruction.
fn main() -> miette::Result<()> {
    let CliArgs {
        run_model,
        population_size,
        max_initial_instructions,
        max_generations,
        num_training_cases,
        lower_input_bound,
        upper_input_bound,
        penalty_value,
        ..
    } = CliArgs::parse();

    let mut rng = rng();

    let training_cases = Uniform::new(lower_input_bound, upper_input_bound)
        .into_diagnostic()?
        .sample_iter(&mut rng)
        .take(num_training_cases)
        .with_target_fn(Input::median);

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

    let umad = Umad::new_with_balanced_deletion(0.1, &gene_generator);

    let make_new_individual = Select::new(lexicase)
        .then(GenomeExtractor)
        .then(Mutate::new(umad))
        .wrap::<GenomeScorer<_, _>>(scorer);

    Serial::new(make_new_individual)
        .or_parallel_if(run_model.is_parallel())
        .until(|_, generation| should_stop(generation, max_generations))
        .evolve((0, population), &mut rng)?;

    Ok(())
}

#[expect(
    clippy::expect_used,
    reason = "best individual exists in non-empty population"
)]
fn should_stop(generation: &Gen, max_generations: usize) -> bool {
    let id = *generation.id();
    let best = Best
        .select(generation.population(), &mut rng())
        .expect("best individual exists in non-empty population");

    println!("Generation {id:4} best is {best}");

    let solved = best.test_results.total().is_some_and(|error| error == &0);

    if solved {
        println!("SUCCESS");
    }

    solved || id >= max_generations
}

fn score_genome(
    genome: &Plushy<PushInstruction>,
    training_cases: &Cases<Input, Output>,
    penalty_value: i128,
) -> TestResults<ErrorValue<i128>> {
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
    penalty_value: i128,
) -> i128 {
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
    Input([a, b, c]): Input,
) -> Result<PushState, StackError> {
    Ok(PushState::builder()
        .with_max_stack_size(1000)
        .with_program(program.to_vec())?
        .with_int_input("a", a)
        .with_int_input("b", b)
        .with_int_input("c", c)
        .with_instruction_step_limit(1_000)
        .build())
}

fn compute_error(final_state: &PushState, penalty_value: i128, expected: i64) -> i128 {
    final_state.stack::<i64>().top().map_or(
        {
            // TODO: When we introduce proper logging, we probably want to bring
            // this message back at some (generally ignored) log
            // level. eprintln!("INFO: Int stack was empty at end of
            // program evaluation");
            penalty_value
        },
        |answer| {
            i128::from(*answer)
                .saturating_sub(i128::from(expected))
                .abs()
        },
    )
}

fn instructions() -> impl Iterator<Item = PushInstruction> {
    let int_instructions = IntInstruction::iter()
        // Restore this line to remove `Min` from the instruction set.
        // .filter(|&i| i != IntInstruction::Min)
        // Restore this line to remove `Clamp` from the instruction set.
        // .filter(|&i| i != IntInstruction::clamp())
        .map(Into::into);
    let bool_instructions = BoolInstruction::iter().map(Into::into);
    let exec_instructions = ExecInstruction::iter()
        // The `ExecInstruction::DupBlock` instruction often leads to substantially more complicated
        // evolved programs which take much longer to run. Restore this `filter` line
        // to remove it from the instruction set.
        // .filter(|&i| i != ExecInstruction::dup_block())
        .map(Into::into);

    let variables = ["a", "b", "c"]
        .into_iter()
        .map(WithInputInstruction::from)
        .map(Into::into);

    int_instructions
        .chain(bool_instructions)
        .chain(exec_instructions)
        .chain(variables)
}
