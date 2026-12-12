use crate::{
    error::InstructionResult,
    instruction::{Instruction, Perform, instruction_error::PushInstructionError},
    push_vm::{
        HasStack,
        stack::{PushOnto, StackDiscard},
    },
};

/// An instruction that takes the top value from the `char` stack and
/// pushes a `bool` on the bool stack that is `true` if that character
/// is whitespace (as defined in
/// [the Unicode standard](https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt)),
/// and `false` otherwise.
///
/// # Inputs
///
/// The `CharInstruction::IsWhitespace` instruction takes the
/// following inputs:
///    - `char` stack
///      - One value
///
/// # Behavior
///
/// The `CharInstruction::IsWhitespace` instruction takes the top
/// value of the `char` stack and pushes a `bool` onto the bool stack
/// that is `true` if that character is whitespace (as described in
/// [the Unicode standard](https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt)),
/// and `false` if it isn't.
///
/// ## Action Table
///
/// The table below indicates the behavior in each of the different
/// cases.
///
///    - The "`char` stack" column indicates the value of the top of the `char`
///      stack, or whether it exists, all before the instruction is executed.
///    - The "`bool` stack" column indicates the value of the top of the `bool`
///      stack after the instruction is executed.
///    - The "Success" column indicates whether the instruction succeeds, and if
///      not what kind of error is returned:
///       - ✅: success
///       - ❗: recoverable error, with links to the error kind
///       - ‼️: fatal error, with links to the error kind
///    - The "Note" column briefly summarizes the action state in that case
///
/// | `char` stack  | `bool` stack  |  Success | Note |
/// | ------------- | ------------- | ------------- | ------------- |
/// | exists | whether the `char` is whitespace | ✅ | |
/// | missing | nothing is pushed onto the `bool` stack | [❗..](crate::push_vm::stack::StackError::Underflow) | State is unchanged |
///
/// # Errors
///
/// Returns a
/// [`StackError::Underflow`](crate::push_vm::stack::StackError::Underflow)
/// error when the `char` stack is empty.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct IsWhitespace;

impl Instruction for IsWhitespace {}

impl<S> Perform<S> for IsWhitespace
where
    S: Clone + HasStack<char> + HasStack<bool>,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        state
            .stack::<char>()
            .top()
            .map(|x| x.is_whitespace())
            .push_onto(state)
            .with_stack_discard::<char>(1)
    }
}

/// An instruction that pushes a `bool` on the bool stack that is `true` if the
/// character on top of the character stack is whitespace (as defined in
/// [the Unicode standard](https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt)),
/// and `false` otherwise. This is *not* consuming in the sense that it leaves
/// the character on top of the character stack unchanged.
///
/// # Inputs
///
/// The `CharInstruction::IsWhitespace` instruction takes the
/// following inputs:
///    - `char` stack
///      - One value
///
/// # Behavior
///
/// The `CharInstruction::IsWhitespace` pushes a `bool` onto the bool stack
/// that is `true` if the character on top of the character stack is a
/// whitespace (as described in [the Unicode standard](https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt)),
/// and `false` if it isn't. This is *not* consuming in the sense that it leaves
/// the character on top of the character stack unchanged.
///
/// ## Action Table
///
/// The table below indicates the behavior in each of the different
/// cases.
///
///    - The "`char` stack" column indicates the value of the top of the `char`
///      stack, or whether it exists, all before the instruction is executed.
///    - The "`bool` stack" column indicates the value of the top of the `bool`
///      stack after the instruction is executed.
///    - The "Success" column indicates whether the instruction succeeds, and if
///      not what kind of error is returned:
///       - ✅: success
///       - ❗: recoverable error, with links to the error kind
///       - ‼️: fatal error, with links to the error kind
///    - The "Note" column briefly summarizes the action state in that case
///
/// | `char` stack  | `bool` stack  |  Success | Note |
/// | ------------- | ------------- | ------------- | ------------- |
/// | exists, remains unchanged | whether the `char` is whitespace | ✅ | The top of the `char` stack remains unchanged |
/// | missing | nothing is pushed onto the `bool` stack | [❗..](crate::push_vm::stack::StackError::Underflow) | State is unchanged |
///
/// # Errors
///
/// Returns a
/// [`StackError::Underflow`](crate::push_vm::stack::StackError::Underflow)
/// error when the `char` stack is empty.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct IsWhitespaceNonConsuming;

impl Instruction for IsWhitespaceNonConsuming {}

impl<S> Perform<S> for IsWhitespaceNonConsuming
where
    S: Clone + HasStack<char> + HasStack<bool>,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        state
            .stack::<char>()
            .top()
            .map(|x| x.is_whitespace())
            .push_onto(state)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prop_assert_eq;
    use test_strategy::proptest;

    use super::{IsWhitespace, IsWhitespaceNonConsuming};
    use crate::{
        instruction::Perform,
        push_vm::{HasStack, push_state::PushState},
    };

    /// Performing `IsWhitespace` when the `char` stack is empty should
    /// return a recoverable error with the state unchanged.
    #[test]
    fn is_alphabetic_empty_stack() {
        let state = PushState::builder()
            .with_max_stack_size(3)
            .with_instruction_step_limit(1_000)
            .with_int_values([5, 8, 9])
            .unwrap()
            .with_bool_values([true, false])
            .unwrap()
            .with_no_program()
            .build();
        let result = IsWhitespace.perform(state).unwrap_err();
        assert!(result.is_recoverable());
        let result_state = result.state();
        assert_eq!(result_state.stack::<i64>().size(), 3);
        assert_eq!(result_state.stack::<bool>().size(), 2);
    }

    /// Performing `IsWhitespace` when the `char` stack is empty should
    /// return a recoverable error with the state unchanged.
    #[test]
    fn is_alphabetic_non_consuming_empty_stack() {
        let state = PushState::builder()
            .with_max_stack_size(3)
            .with_instruction_step_limit(1_000)
            .with_int_values([5, 8, 9])
            .unwrap()
            .with_bool_values([true, false])
            .unwrap()
            .with_no_program()
            .build();
        let result = IsWhitespaceNonConsuming.perform(state).unwrap_err();
        assert!(result.is_recoverable());
        let result_state = result.state();
        assert_eq!(result_state.stack::<i64>().size(), 3);
        assert_eq!(result_state.stack::<bool>().size(), 2);
    }

    #[proptest]
    // We need to make sure that `x` is greater than `i64::MIN` since
    // we handle that case differently. This is described in the documentation
    // for `Abs`, and handled in the preceding test.
    fn is_alphabetic(c: char) {
        let state = PushState::builder()
            .with_max_stack_size(1)
            .with_instruction_step_limit(1_000)
            .with_char_values(std::iter::once(c))
            .unwrap()
            .with_no_program()
            .build();
        let result = IsWhitespace.perform(state).unwrap();
        prop_assert_eq!(result.stack::<char>().size(), 0);
        prop_assert_eq!(result.stack::<bool>().size(), 1);
        prop_assert_eq!(*result.stack::<bool>().top().unwrap(), c.is_whitespace());
    }

    #[proptest]
    // We need to make sure that `x` is greater than `i64::MIN` since
    // we handle that case differently. This is described in the documentation
    // for `Abs`, and handled in the preceding test.
    fn is_alphabetic_non_consuming(c: char) {
        let state = PushState::builder()
            .with_max_stack_size(1)
            .with_instruction_step_limit(1_000)
            .with_char_values(std::iter::once(c))
            .unwrap()
            .with_no_program()
            .build();
        let result = IsWhitespaceNonConsuming.perform(state).unwrap();
        prop_assert_eq!(result.stack::<char>().size(), 1);
        prop_assert_eq!(*result.stack::<char>().top().unwrap(), c);
        prop_assert_eq!(result.stack::<bool>().size(), 1);
        prop_assert_eq!(*result.stack::<bool>().top().unwrap(), c.is_whitespace());
    }
}
