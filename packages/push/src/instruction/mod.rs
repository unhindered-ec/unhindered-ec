use ordered_float::OrderedFloat;
use printing::{PrintNewline, PrintPeriod, PrintSpace, PrintString};

use self::instruction_error::PushInstructionError;
pub use self::{
    bool::BoolInstruction,
    char::CharInstruction,
    exec::ExecInstruction,
    float::FloatInstruction,
    int::{IntInstruction, IntInstructionError},
};
use crate::{
    error::{InstructionResult, MapInstructionError},
    instruction::{printing::PrintChar, with_input::WithInputInstruction},
};

pub mod common;
pub mod constant_expression;
pub mod instruction_error;
pub mod printing;
pub mod with_input;

mod bool;
mod char;
mod exec;
mod float;
mod int;

/*
 * exec_if requires a boolean and two (additional) values on the exec stack.
 * If the bool is true, we remove the second of the two exec stack values,
 * and if it's false, we remove the first.
 */

/*
 * exec_while requires a boolean and one additional value on the exec stack.
 * If the bool is true, then you push a copy of the "body" onto the exec,
 * followed by another copy of exec_while.
 */

/*
 * Instructions that are generic over stacks:
 *
 * - push
 * - pop
 * - dup (int_dup, exec_dup, bool_dup, ...)
 */

pub trait Instruction {}

pub trait Perform<S> {
    type Error;

    /// # Errors
    ///
    /// Returns an error if the instruction being performed
    /// returns some kind of error. This could include things like
    /// stack over- or underflows, or numeric errors like integer overflow.
    fn perform(&self, state: S) -> InstructionResult<S, Self::Error>;
}

static_assertions::assert_obj_safe!(Perform<(), Error = ()>);

impl<T, S> Perform<S> for Box<T>
where
    T: Perform<S> + ?Sized,
{
    type Error = T::Error;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        (**self).perform(state)
    }
}
impl<T> Instruction for Box<T> where T: Instruction + ?Sized {}

#[derive(Clone, Eq, PartialEq, Debug)]
#[non_exhaustive]
pub enum PushInstruction {
    WithInput(WithInputInstruction),
    Exec(ExecInstruction<Self>),
    BoolInstruction(BoolInstruction),
    CharInstruction(CharInstruction),
    IntInstruction(IntInstruction),
    FloatInstruction(FloatInstruction),
    PrintSpace(PrintSpace),
    PrintNewline(PrintNewline),
    PrintPeriod(PrintPeriod),
    PrintString(PrintString),
}

impl PushInstruction {
    /// Push a boolean value onto the bool stack
    ///
    /// This is typically used to push constant values
    /// or argument values onto this stack.
    #[must_use]
    pub fn push_bool(b: bool) -> Self {
        BoolInstruction::push(b).into()
    }

    /// Push an `i64` value onto the int stack
    ///
    /// This is typically used to push constant values
    /// or argument values onto this stack.
    #[must_use]
    pub fn push_int(i: i64) -> Self {
        IntInstruction::push(i).into()
    }

    /// Push an `OrderedFloat<f64>` value onto the float stack
    ///
    /// This is typically used to push constant values
    /// or argument values onto this stack.
    #[must_use]
    pub fn push_float(f: OrderedFloat<f64>) -> Self {
        FloatInstruction::push_ordered_float(f).into()
    }

    /// Push a character onto the character stack
    ///
    /// This is typically used to push constant values
    /// or argument values onto this stack.
    #[must_use]
    pub fn push_char(c: char) -> Self {
        CharInstruction::Push(c).into()
    }
}

impl Instruction for PushInstruction {}

impl<S> Perform<S> for PushInstruction
where
    S: Clone,
    WithInputInstruction: Perform<S, Error: Into<PushInstructionError>>,
    ExecInstruction<Self>: Perform<S, Error: Into<PushInstructionError>>,
    BoolInstruction: Perform<S, Error: Into<PushInstructionError>>,
    CharInstruction: Perform<S, Error: Into<PushInstructionError>>,
    IntInstruction: Perform<S, Error: Into<PushInstructionError>>,
    FloatInstruction: Perform<S, Error: Into<PushInstructionError>>,
    PrintString: Perform<S, Error: Into<PushInstructionError>>,
    PrintChar<' '>: Perform<S, Error: Into<PushInstructionError>>,
    PrintChar<'\n'>: Perform<S, Error: Into<PushInstructionError>>,
    PrintChar<'.'>: Perform<S, Error: Into<PushInstructionError>>,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        match self {
            Self::WithInput(i) => i.perform(state).map_err_into(),
            Self::Exec(i) => i.perform(state).map_err_into(),
            Self::BoolInstruction(i) => i.perform(state).map_err_into(),
            Self::CharInstruction(i) => i.perform(state).map_err_into(),
            Self::IntInstruction(i) => i.perform(state).map_err_into(),
            Self::FloatInstruction(i) => i.perform(state).map_err_into(),
            Self::PrintString(i) => i.perform(state).map_err_into(),
            Self::PrintSpace(i) => i.perform(state).map_err_into(),
            Self::PrintNewline(i) => i.perform(state).map_err_into(),
            Self::PrintPeriod(i) => i.perform(state).map_err_into(),
        }
    }
}

pub trait NumOpens {
    fn num_opens(&self) -> usize {
        0
    }
}

static_assertions::assert_obj_safe!(NumOpens);

impl NumOpens for PushInstruction {
    fn num_opens(&self) -> usize {
        match self {
            Self::Exec(i) => i.num_opens(),
            _ => 0,
        }
    }
}

impl std::fmt::Display for PushInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WithInput(instruction) => instruction.fmt(f),
            Self::Exec(instruction) => write!(f, "Exec-{instruction}"),
            Self::BoolInstruction(instruction) => write!(f, "Bool-{instruction}"),
            Self::CharInstruction(instruction) => write!(f, "Char-{instruction}"),
            Self::IntInstruction(instruction) => write!(f, "Int-{instruction}"),
            Self::FloatInstruction(instruction) => write!(f, "Float-{instruction}"),
            Self::PrintString(instruction) => write!(f, "PrintString({})", instruction.0),
            Self::PrintSpace(_) => write!(f, "PrintSpace"),
            Self::PrintNewline(_) => write!(f, "PrintNewline"),
            Self::PrintPeriod(_) => write!(f, "PrintPeriod"),
        }
    }
}
