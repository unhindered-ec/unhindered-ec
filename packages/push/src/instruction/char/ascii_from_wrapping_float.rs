use ordered_float::OrderedFloat;

use crate::{
    error::InstructionResult,
    instruction::{Instruction, Perform, instruction_error::PushInstructionError},
    push_vm::{
        HasStack,
        stack::{PushOnto, StackDiscard},
    },
};

/// An instruction that takes the top value from the `f64` stack and
/// converts it to an ASCII `char`, modding it by 128 to ensure that
/// the resulting value is a legal ASCII character code.
///
/// By using `.rem_euclid()` to compute the modulus, we're guaranteed
/// that we can interpret any value on the `f64` as a legal ASCII character
/// code. An alternative would be to have this instruction "fail"
/// in some way if the value on the `f64` stack was outside the range
/// 0..128, presumably by either skipping the instruction or
/// generating a fatal error and terminating program evaluation. Neither of
/// these options seem terribly reasonable from an evolutionary standpoint.
/// Skipping would leave the value on the `f64` stack, which would
/// be quite "surprising" and almost certainly lead to unexpected behavior.
/// Failing doesn't seem to be in the spirit of Push, where we try to make
/// sure almost every instruction "succeeds" in some reasonable way.
///
/// # Inputs
///
/// The `CharInstruction::AsciiFromWrappingFloat` instruction takes the
/// following inputs:
///    - `f64` stack
///      - One value
///
/// # Behavior
///
/// The `CharInstruction::AsciiFromWrappingFloat` instruction takes the top
/// value of the `f64` stack and converts it to an ASCII character after taking
/// it modulo 128 to ensure that it's a legal ASCII character code.
///
/// The conversion from `f64` to `i128` uses Rust's saturating float-to-integer
/// cast semantics:
///
/// - Fractional values are truncated toward zero.
/// - `NaN` becomes `0`, which maps to `'\0'`.
/// - `+∞` and finite values above `i128::MAX` become `i128::MAX`, which is
///   congruent to `127` modulo 128, so they map to `'\u{7f}'`.
/// - `-∞` and finite values below `i128::MIN` become `i128::MIN`, which is
///   congruent to `0` modulo 128, so they map to `'\0'`.
///
/// If the `char` stack is full before this instruction is performed, then a
/// fatal [`StackError::Overflow`](crate::push_vm::stack::StackError::Overflow)
/// is returned and the state is otherwise
/// unchanged. In particular, the top value of the `f64` stack is *not*
/// consumed in that case.
///
/// ## Action Table
///
/// The table below indicates the behavior in each of the different
/// cases.
///
///    - The "`f64` stack" column indicates the value of the top of the `f64`
///      stack, or whether it exists, all before the instruction is executed.
///    - The "`char` stack" column indicates the value of the top of the `char`
///      stack after the instruction is executed.
///    - The "Success" column indicates whether the instruction succeeds, and if
///      not what kind of error is returned:
///       - ✅: success
///       - ❗: recoverable error, with links to the error kind
///       - ‼️: fatal error, with links to the error kind
///    - The "Note" column briefly summarizes the action state in that case
///
/// | `f64` stack  | `char` stack  |  Success | Note |
/// | ------------- | ------------- | ------------- | ------------- |
/// | exists | ASCII char | ✅ | |
/// | missing | nothing is pushed onto the `char` stack | [❗..](crate::push_vm::stack::StackError::Underflow) | State is unchanged |
/// | exists | full, so nothing is pushed | [‼️..](crate::push_vm::stack::StackError::Overflow) | State is unchanged; `f64` value is not consumed |
///
/// # Errors
///
/// Returns
/// [`StackError::Underflow`](crate::push_vm::stack::StackError::Underflow)
/// when the `f64` stack is empty, and a fatal
/// [`StackError::Overflow`](crate::push_vm::stack::StackError::Overflow)
/// when the `char` stack is full.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct AsciiFromWrappingFloat;

impl Instruction for AsciiFromWrappingFloat {}

impl<S> Perform<S> for AsciiFromWrappingFloat
where
    S: Clone + HasStack<OrderedFloat<f64>> + HasStack<char>,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        let float_stack = state.stack::<OrderedFloat<f64>>();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "We know that after taking `.rem_euclid(128)`, the value will be in the \
                      range 0..128 and will fit in a `u8`."
        )]
        #[expect(
            clippy::as_conversions,
            reason = "We know that the value is in the range 0..128 and thus can be converted \
                      safely to a `u8` and then to a `char`."
        )]
        let ascii_character = float_stack
            .top()
            .map(|x| ((x.0 as i128).rem_euclid(128)) as u8 as char);
        ascii_character
            .push_onto(state)
            .with_stack_discard::<OrderedFloat<f64>>(1)
    }
}

#[cfg(test)]
mod tests {
    use ordered_float::OrderedFloat;
    use proptest::prop_assert_eq;
    use test_strategy::proptest;

    use super::*;
    use crate::{
        instruction::instruction_error::PushInstructionError,
        push_vm::{push_state::PushState, stack::StackError},
    };

    /// Performing `AsciiFromWrappingFloat` when the `f64` stack is empty
    /// should return a recoverable error with the state unchanged.
    #[test]
    fn ascii_from_wrapping_float_empty_stack() {
        let state = PushState::builder()
            .with_max_stack_size(3)
            .with_instruction_step_limit(1_000)
            .with_char_values(['a', 'b', 'c'])
            .unwrap()
            .with_bool_values([true, false])
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap_err();
        assert!(result.is_recoverable());
        let result_state = result.state();
        assert_eq!(result_state.stack::<char>().size(), 3);
        assert_eq!(result_state.stack::<bool>().size(), 2);
    }

    #[test]
    fn ascii_from_wrapping_float() {
        let input = OrderedFloat(65.0);
        let state = PushState::builder()
            .with_instruction_step_limit(1_000)
            .with_max_stack_size(1)
            .with_float_values(std::iter::once(input))
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap();
        assert_eq!(result.stack::<char>().size(), 1);
        assert_eq!(*result.stack::<char>().top().unwrap(), 'A');
    }

    #[test]
    fn ascii_from_wrapping_float_overflow() {
        let input = OrderedFloat(128.0);
        let state = PushState::builder()
            .with_max_stack_size(1)
            .with_instruction_step_limit(1_000)
            .with_float_values(std::iter::once(input))
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap();
        assert_eq!(result.stack::<char>().size(), 1);
        assert_eq!(*result.stack::<char>().top().unwrap(), '\0');
    }

    #[test]
    fn ascii_from_wrapping_float_underflow() {
        let input = OrderedFloat(-1.0);
        let state = PushState::builder()
            .with_instruction_step_limit(1_000)
            .with_max_stack_size(1)
            .with_float_values(std::iter::once(input))
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap();
        assert_eq!(result.stack::<char>().size(), 1);
        assert_eq!(*result.stack::<char>().top().unwrap(), '\u{7f}');
    }

    #[test]
    fn ascii_from_wrapping_float_edge_cases() {
        let cases = [
            (f64::NAN, '\0'),
            (f64::INFINITY, '\u{7f}'),
            (f64::NEG_INFINITY, '\0'),
            (f64::MAX, '\u{7f}'),
            (f64::MIN, '\0'),
            (-0.0, '\0'),
            (-0.5, '\0'),
            (-1.5, '\u{7f}'),
            (127.9, '\u{7f}'),
            (128.0, '\0'),
        ];
        for (input, expected) in cases {
            let state = PushState::builder()
                .with_max_stack_size(1)
                .with_instruction_step_limit(1_000)
                .with_float_values(std::iter::once(OrderedFloat(input)))
                .unwrap()
                .with_no_program()
                .build();
            let result = AsciiFromWrappingFloat.perform(state).unwrap();
            assert_eq!(
                result.stack::<OrderedFloat<f64>>().size(),
                0,
                "input {input:?}"
            );
            assert_eq!(result.stack::<char>().size(), 1, "input {input:?}");
            assert_eq!(
                *result.stack::<char>().top().unwrap(),
                expected,
                "input {input:?}"
            );
        }
    }

    #[test]
    fn ascii_from_wrapping_float_full_char_stack_does_not_consume_input() {
        let state = PushState::builder()
            .with_max_stack_size(1)
            .with_instruction_step_limit(1_000)
            .with_char_values(['a'])
            .unwrap()
            .with_float_values(std::iter::once(OrderedFloat(66.0)))
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap_err();
        assert!(result.is_fatal());
        assert_eq!(
            result.error(),
            &PushInstructionError::StackError(StackError::Overflow {
                stack_type: "char",
                max_size: 1,
            })
        );
        let result_state = result.state();
        assert_eq!(*result_state.stack::<char>().top().unwrap(), 'a');
        assert_eq!(
            result_state.stack::<OrderedFloat<f64>>().top().unwrap(),
            &OrderedFloat(66.0)
        );
    }

    #[expect(
        clippy::as_conversions,
        reason = "We know that the value is in the range 0..128 so these conversions are safe."
    )]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "We know that after taking `.rem_euclid(128)`, the value will be in the range \
                  0..128 and will fit in a `u8`."
    )]
    #[proptest]
    fn ascii_from_wrapping_float_proptest(x: f64) {
        let state = PushState::builder()
            .with_max_stack_size(1)
            .with_instruction_step_limit(1_000)
            .with_float_values(std::iter::once(OrderedFloat(x)))
            .unwrap()
            .with_no_program()
            .build();
        let result = AsciiFromWrappingFloat.perform(state).unwrap();
        prop_assert_eq!(result.stack::<OrderedFloat<f64>>().size(), 0);
        prop_assert_eq!(result.stack::<char>().size(), 1);
        let top_char = *result.stack::<char>().top().unwrap();
        let top_char_ascii = top_char as u8;
        prop_assert_eq!(top_char_ascii, (x as i128).rem_euclid(128) as u8);
    }
}
