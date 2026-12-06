use std::fmt::{self, Display, Formatter};

use strum::IntoEnumIterator;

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
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub enum StackInstruction<T, P = PushValue<T>> {
    Pop(Pop<T>),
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

impl<T, P> Display for StackInstruction<T, P>
where
    P: Display,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pop(_) => f.write_str("Pop"),
            Self::Push(push) => push.fmt(f),
            Self::Dup(_) => f.write_str("Dup"),
            Self::Swap(_) => f.write_str("Swap"),
            Self::IsEmpty(_) => f.write_str("IsEmpty"),
            Self::StackDepth(_) => f.write_str("StackDepth"),
            Self::Flush(_) => f.write_str("Flush"),
        }
    }
}

impl<T, P> IntoEnumIterator for StackInstruction<T, P>
where
    T: Clone,
    P: Clone + Default,
{
    type Iterator = std::array::IntoIter<Self, 7>;

    fn iter() -> Self::Iterator {
        [
            Self::pop(),
            Self::Push(P::default()),
            Self::dup(),
            Self::swap(),
            Self::is_empty(),
            Self::stack_depth(),
            Self::flush(),
        ]
        .into_iter()
    }
}

impl<T, P> NumOpens for StackInstruction<T, P> {}

impl<T, P> Instruction for StackInstruction<T, P> {}

impl<S, T, P> Perform<S> for StackInstruction<T, P>
where
    S: Clone + HasStack<T> + HasStack<bool> + HasStack<i64>,
    T: Clone,
    // Every arm must return a `StackError`. Use `P::Error: Into<StackError>`
    // and `map_err_into()` if a push type needs its own error type.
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

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::StackInstruction;

    #[test]
    fn iter_gives_each_instruction() {
        assert_eq!(
            StackInstruction::<bool>::iter().collect::<Vec<_>>(),
            [
                StackInstruction::pop(),
                StackInstruction::push(false),
                StackInstruction::dup(),
                StackInstruction::swap(),
                StackInstruction::is_empty(),
                StackInstruction::stack_depth(),
                StackInstruction::flush(),
            ]
        );
    }
}
