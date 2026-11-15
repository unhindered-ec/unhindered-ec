use super::{Dup, Flush, IsEmpty, Pop, PushValue, StackDepth, Swap};
use crate::{
    error::{InstructionResult, MapInstructionError},
    instruction::{Instruction, NumOpens, Perform},
    push_vm::{HasStack, stack::StackError},
};

/// The instructions that every stack of type `T` has.
///
/// The typed instruction enums (for example
/// [`BoolInstruction`](crate::instruction::BoolInstruction)) include these
/// instructions instead of listing each one again.
///
/// `P` is the type that holds the value of the `Push` instruction. A stack can
/// set `P` to `Box<PushValue<T>>` if `T` contains the instruction type itself.
// `Display` and `IntoEnumIterator` are written by hand. The strum derives copy
// only the `where` clause of the enum, and the enum must have no bounds.
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, push_macros::StrumDisplay, push_macros::StrumEnumIter,
)]
#[non_exhaustive]
#[must_use]
pub enum StackInstruction<T, P = PushValue<T>> {
    Pop(Pop<T>),
    #[push_strum(to_string("{0}"))]
    Push(P),
    Dup(Dup<T>),
    Swap(Swap<T>),
    IsEmpty(IsEmpty<T>),
    StackDepth(StackDepth<T>),
    Flush(Flush<T>),
}

impl<T, P> StackInstruction<T, PushValue<P>> {
    pub const fn push(value: P) -> Self {
        Self::Push(PushValue::new(value))
    }
}

impl<T, P> StackInstruction<T, P> {
    pub const fn pop() -> Self {
        Self::Pop(Pop::new())
    }
    pub const fn dup() -> Self {
        Self::Dup(Dup::new())
    }
    pub const fn swap() -> Self {
        Self::Swap(Swap::new())
    }
    pub const fn is_empty() -> Self {
        Self::IsEmpty(IsEmpty::new())
    }
    pub const fn stack_depth() -> Self {
        Self::StackDepth(StackDepth::new())
    }
    pub const fn flush() -> Self {
        Self::Flush(Flush::new())
    }
}

impl<T, P> NumOpens for StackInstruction<T, P> {}

impl<T, P> Instruction for StackInstruction<T, P> {}

impl<S, T, P> Perform<S> for StackInstruction<T, P>
where
    S: Clone + HasStack<T> + HasStack<bool> + HasStack<i64>,
    T: Clone,
    P: Perform<S, Error = StackError>,
{
    type Error = StackError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        match self {
            Self::Pop(pop) => pop.perform(state),
            Self::Push(push) => push.perform(state),
            Self::Dup(dup) => dup.perform(state),
            Self::Swap(swap) => swap.perform(state),
            Self::IsEmpty(is_empty) => is_empty.perform(state),
            Self::StackDepth(stack_depth) => stack_depth.perform(state),
            Self::Flush(flush) => flush.perform(state).map_err_into(),
        }
    }
}
