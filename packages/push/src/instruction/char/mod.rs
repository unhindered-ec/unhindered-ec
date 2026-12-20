mod ascii_from_wrapping_float;
mod ascii_from_wrapping_integer;
mod is_alphabetic;
mod is_ascii_digit;
mod is_whitespace;
mod to_ascii_lowercase;
mod to_ascii_uppercase;

use ascii_from_wrapping_float::AsciiFromWrappingFloat;
use ascii_from_wrapping_integer::AsciiFromWrappingInteger;
use is_alphabetic::{IsAlphabetic, IsAlphabeticNonConsuming};
use is_ascii_digit::{IsAsciiDigit, IsAsciiDigitNonConsuming};
use is_whitespace::{IsWhitespace, IsWhitespaceNonConsuming};
use ordered_float::OrderedFloat;
use strum_macros::EnumIter;
use to_ascii_lowercase::ToAsciiLowercase;
use to_ascii_uppercase::ToAsciiUppercase;

use super::{
    Instruction, PushInstruction, PushInstructionError,
    common::{Dup, Flush, IsEmpty, Pop, PushValue, StackDepth, Swap},
    printing::{Print, PrintLn},
};
use crate::{
    error::{InstructionResult, MapInstructionError},
    instruction::Perform,
    push_vm::{HasStack, push_io::HasStdout},
};

/// The variants of `CharInstruction` represent all the instructions that
/// primarily act on the character stack.
#[derive(Debug, strum_macros::Display, Copy, Clone, PartialEq, Eq, EnumIter)]
#[non_exhaustive]
#[must_use]
pub enum CharInstruction {
    // "Common" instructions specialized for the character stack
    Pop(Pop<char>),
    #[strum(to_string = "{0}")]
    Push(PushValue<char>),
    Dup(Dup<char>),
    Swap(Swap<char>),
    IsEmpty(IsEmpty<char>),
    StackDepth(StackDepth<char>),
    Flush(Flush<char>),
    Print(Print<char>),
    PrintLn(PrintLn<char>),

    /// Convert the top of the integer stack to a character,
    /// and push that character to the top of the character stack.
    /// To ensure that the integer is a legal ASCII code, we'll
    /// take it mod 128 before converting it to a character.
    /// Note that this does *not* support more complex Unicode
    /// characters.
    AsciiFromWrappingInteger(AsciiFromWrappingInteger),

    /// Convert the top of the float stack to a character,
    /// and push that character to the top of the character stack.
    /// To ensure that the float is a legal ASCII code, we mod
    /// it by 128 before converting it to a character.
    /// Note that this does *not* support more complex Unicode
    /// characters.
    AsciiFromWrappingFloat(AsciiFromWrappingFloat),

    /// Take the top of the character stack, and push a boolean
    /// onto the bool stack that is true if that character was
    /// alphabetic, and false otherwise.
    IsAlphabetic(IsAlphabetic),

    /// Push a boolean onto the bool stack that is `true` if the
    /// character at the top of the character stack is alphabetic,
    /// and `false` otherwise. This does *not* consume the value
    /// at the top of the character stack, i.e., it is still there
    /// unchanged after this instruction is performed.
    IsAlphabeticNonConsuming(IsAlphabeticNonConsuming),

    /// Take the top of the character stack, and push a boolean
    /// onto the bool stack that is true if that character was
    /// a digit, and false otherwise.
    IsAsciiDigit(IsAsciiDigit),

    /// Push a boolean onto the bool stack that is `true` if the
    /// character at the top of the character stack is a digit,
    /// and `false` otherwise. This does *not* consume the value
    /// at the top of the character stack, i.e., it is still there
    /// unchanged after this instruction is performed.
    IsAsciiDigitNonConsuming(IsAsciiDigitNonConsuming),

    /// Take the top of the character stack, and push a boolean
    /// onto the bool stack that is true if that character was
    /// whitespace, and false otherwise.
    IsWhitespace(IsWhitespace),

    /// Push a boolean onto the bool stack that is `true` if the
    /// character at the top of the character stack is whitespace,
    /// and `false` otherwise. This does *not* consume the value
    /// at the top of the character stack, i.e., it is still there
    /// unchanged after this instruction is performed.
    IsWhitespaceNonConsuming(IsWhitespaceNonConsuming),

    /// Convert the top of the character stack to ASCII lowercase
    /// if it's an ASCII uppercase letter. Otherwise leave it unchanged.
    ToAsciiLowercase(ToAsciiLowercase),

    /// Convert the top of the character stack to ASCII uppercase
    /// if it's an ASCII lowercase letter. Otherwise leave it unchanged.
    ToAsciiUppercase(ToAsciiUppercase),
}

impl CharInstruction {
    pub const fn pop() -> Self {
        Self::Pop(Pop::<char>::new())
    }
    pub const fn push(value: char) -> Self {
        Self::Push(PushValue::<char>::new(value))
    }
    pub const fn dup() -> Self {
        Self::Dup(Dup::<char>::new())
    }
    pub const fn swap() -> Self {
        Self::Swap(Swap::<char>::new())
    }
    pub const fn is_empty() -> Self {
        Self::IsEmpty(IsEmpty::<char>::new())
    }
    pub const fn stack_depth() -> Self {
        Self::StackDepth(StackDepth::<char>::new())
    }
    pub const fn flush() -> Self {
        Self::Flush(Flush::<char>::new())
    }
    pub const fn print() -> Self {
        Self::Print(Print::<char>::new())
    }
    pub const fn print_ln() -> Self {
        Self::PrintLn(PrintLn::<char>::new())
    }
    pub const fn ascii_from_wrapping_integer() -> Self {
        Self::AsciiFromWrappingInteger(AsciiFromWrappingInteger)
    }
    pub const fn ascii_from_wrapping_float() -> Self {
        Self::AsciiFromWrappingFloat(AsciiFromWrappingFloat)
    }
    pub const fn is_alphabetic() -> Self {
        Self::IsAlphabetic(IsAlphabetic)
    }
    pub const fn is_alphabetic_non_consuming() -> Self {
        Self::IsAlphabeticNonConsuming(IsAlphabeticNonConsuming)
    }
    pub const fn is_ascii_digit() -> Self {
        Self::IsAsciiDigit(IsAsciiDigit)
    }
    pub const fn is_ascii_digit_non_consuming() -> Self {
        Self::IsAsciiDigitNonConsuming(IsAsciiDigitNonConsuming)
    }
    pub const fn is_whitespace() -> Self {
        Self::IsWhitespace(IsWhitespace)
    }
    pub const fn is_whitespace_non_consuming() -> Self {
        Self::IsWhitespaceNonConsuming(IsWhitespaceNonConsuming)
    }
    pub const fn to_ascii_lowercase() -> Self {
        Self::ToAsciiLowercase(ToAsciiLowercase)
    }
    pub const fn to_ascii_uppercase() -> Self {
        Self::ToAsciiUppercase(ToAsciiUppercase)
    }
}

impl From<CharInstruction> for PushInstruction {
    fn from(instr: CharInstruction) -> Self {
        Self::CharInstruction(instr)
    }
}

impl From<Pop<char>> for CharInstruction {
    fn from(pop: Pop<char>) -> Self {
        Self::Pop(pop)
    }
}

impl From<PushValue<char>> for CharInstruction {
    fn from(push: PushValue<char>) -> Self {
        Self::Push(push)
    }
}

impl From<Dup<char>> for CharInstruction {
    fn from(dup: Dup<char>) -> Self {
        Self::Dup(dup)
    }
}

impl From<Swap<char>> for CharInstruction {
    fn from(swap: Swap<char>) -> Self {
        Self::Swap(swap)
    }
}

impl From<IsEmpty<char>> for CharInstruction {
    fn from(is_empty: IsEmpty<char>) -> Self {
        Self::IsEmpty(is_empty)
    }
}

impl From<StackDepth<char>> for CharInstruction {
    fn from(stack_depth: StackDepth<char>) -> Self {
        Self::StackDepth(stack_depth)
    }
}

impl From<Flush<char>> for CharInstruction {
    fn from(flush: Flush<char>) -> Self {
        Self::Flush(flush)
    }
}

impl Instruction for CharInstruction {}

impl<S> Perform<S> for CharInstruction
where
    S: Clone
        + HasStack<char>
        + HasStack<bool>
        + HasStack<i64>
        + HasStack<OrderedFloat<f64>>
        + HasStdout,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        match self {
            Self::Pop(pop) => pop.perform(state).map_err_into(),
            Self::Push(push) => push.perform(state).map_err_into(),
            Self::Dup(dup) => dup.perform(state).map_err_into(),
            Self::Swap(swap) => swap.perform(state).map_err_into(),
            Self::IsEmpty(is_empty) => is_empty.perform(state).map_err_into(),
            Self::StackDepth(stack_depth) => stack_depth.perform(state).map_err_into(),
            Self::Flush(flush) => flush.perform(state).map_err_into(),
            Self::Print(print) => print.perform(state).map_err_into(),
            Self::PrintLn(println) => println.perform(state).map_err_into(),
            Self::AsciiFromWrappingInteger(ascii_wrap) => ascii_wrap.perform(state),
            Self::AsciiFromWrappingFloat(ascii_wrap) => ascii_wrap.perform(state),
            Self::IsAlphabetic(is_alphabetic) => is_alphabetic.perform(state),
            Self::IsAlphabeticNonConsuming(is_alphabetic_non_consuming) => {
                is_alphabetic_non_consuming.perform(state)
            }
            Self::IsAsciiDigit(is_ascii_digit) => is_ascii_digit.perform(state),
            Self::IsAsciiDigitNonConsuming(is_ascii_digit_non_consuming) => {
                is_ascii_digit_non_consuming.perform(state)
            }
            Self::IsWhitespace(is_whitespace) => is_whitespace.perform(state),
            Self::IsWhitespaceNonConsuming(is_whitespace_non_consuming) => {
                is_whitespace_non_consuming.perform(state)
            }
            Self::ToAsciiLowercase(to_ascii_lowercase) => to_ascii_lowercase.perform(state),
            Self::ToAsciiUppercase(to_ascii_uppercase) => to_ascii_uppercase.perform(state),
        }
    }
}

/*
All the `char` instructions from Clojush:
https://github.com/lspector/Clojush/blob/master/src/clojush/instructions/char.clj

- allfromstring (push all the chars in a string on the char stack)
- frominteger
   - Mod by 128 to force an ASCII code
- fromfloat
   - Convert to int and mod by 128
- isletter
- isdigit
- iswhitespace
- touppercase
- tolowercase
   - Leave char alone if not a letter

Must be "common" instructions shared across all stacks:
- eq
- ord
- eq_ignore_ascii_case

(define-registered
  char_allfromstring
  ^{:stack-types [:char :string]}
  (fn [state]
    (if (empty? (:string state))
      state
      (loop [char-list (reverse (top-item :string state))
             loop-state (pop-item :string state)]
        (if (empty? char-list)
          loop-state
          (recur (rest char-list)
                 (push-item (first char-list) :char loop-state)))))))

(define-registered
  char_frominteger
  ^{:stack-types [:char :integer]}
  (fn [state]
    (if (not (empty? (:integer state)))
      (let [item (stack-ref :integer 0 state)]
        (->> (pop-item :integer state)
             (push-item (char (mod item 128)) :char)))
      state)))

(define-registered
  char_fromfloat
  ^{:stack-types [:char :float]}
  (fn [state]
    (if (not (empty? (:float state)))
      (let [item (stack-ref :float 0 state)]
        (->> (pop-item :float state)
             (push-item (char (mod (long item) 128)) :char)))
      state)))

(define-registered
  char_isletter
  ^{:stack-types [:char :boolean]}
  (fn [state]
    (if (not (empty? (:char state)))
      (let [item (stack-ref :char 0 state)]
        (->> (pop-item :char state)
             (push-item (Character/isLetter item)
                        :boolean)))
      state)))

(define-registered
  char_isdigit
  ^{:stack-types [:char :boolean]}
  (fn [state]
    (if (not (empty? (:char state)))
      (let [item (stack-ref :char 0 state)]
        (->> (pop-item :char state)
             (push-item (Character/isDigit item)
                        :boolean)))
      state)))

(define-registered
  char_iswhitespace
  ^{:stack-types [:char :boolean]}
  (fn [state]
    (if (not (empty? (:char state)))
      (let [item (stack-ref :char 0 state)]
        (->> (pop-item :char state)
             (push-item (or (= item \newline)
                            (= item \space)
                            (= item \tab))
                        :boolean)))
      state)))

(define-registered
  char_uppercase
  ^{:stack-types [:char]}
  (fn [state]
    (if (not (empty? (:char state)))
      (let [cha (stack-ref :char 0 state)]
        (->> (pop-item :char state)
             (push-item
              (if (and (>= (int cha) 97) (<= (int cha) 122))
                (char (- (int cha) 32))
                cha)
              :char)))
      state)))

(define-registered
  char_lowercase
  ^{:stack-types [:char]}
  (fn [state]
    (if (not (empty? (:char state)))
      (let [cha (stack-ref :char 0 state)]
        (->> (pop-item :char state)
             (push-item
              (if (and (>= (int cha) 65) (<= (int cha) 90))
                (char (+ (int cha) 32))
                cha)
              :char)))
      state)))
 */

#[cfg(test)]
mod tests {
    use ordered_float::OrderedFloat;
    use strum::IntoEnumIterator;
    use test_strategy::proptest;

    use super::CharInstruction;
    use crate::{
        instruction::{Perform, PushInstruction},
        push_vm::{HasStack, push_state::PushState},
    };

    fn empty_state() -> PushState {
        PushState::builder()
            .with_max_stack_size(4)
            .with_no_program()
            .with_instruction_step_limit(1_000)
            .build()
    }

    #[test]
    fn manual_push_display() {
        assert_eq!(format!("{}", CharInstruction::push('a')), "Push(a)");
    }

    #[test]
    fn common_instructions_operate_on_the_char_stack() {
        let state = empty_state();
        let state = CharInstruction::push('a').perform(state).unwrap();
        let state = CharInstruction::push('b').perform(state).unwrap();
        let state = CharInstruction::swap().perform(state).unwrap();
        let (top, second) = state.stack::<char>().top2().unwrap();
        assert_eq!(*top, 'a');
        assert_eq!(*second, 'b');

        let state = CharInstruction::dup().perform(state).unwrap();
        assert_eq!(state.stack::<char>().size(), 3);
        let state = CharInstruction::pop().perform(state).unwrap();
        assert_eq!(state.stack::<char>().size(), 2);

        let state = CharInstruction::stack_depth().perform(state).unwrap();
        assert_eq!(*state.stack::<i64>().top().unwrap(), 2);
        let state = CharInstruction::is_empty().perform(state).unwrap();
        assert!(!*state.stack::<bool>().top().unwrap());

        let state = CharInstruction::print().perform(state).unwrap();
        let state = CharInstruction::print_ln().perform(state).unwrap();
        assert_eq!(state.stack::<char>().size(), 0);
        assert_eq!(state.stdout_string().unwrap(), "ab\n");
    }

    #[test]
    fn flush_empties_the_char_stack() {
        let state = empty_state();
        let state = CharInstruction::push('x').perform(state).unwrap();
        let state = CharInstruction::flush().perform(state).unwrap();
        assert!(state.stack::<char>().is_empty());
    }

    #[test]
    fn pop_underflow_is_recoverable() {
        let state = empty_state();
        let result = CharInstruction::pop().perform(state).unwrap_err();
        assert!(result.is_recoverable());
    }

    #[test]
    fn push_char_instruction_round_trip() {
        let state = empty_state();
        let instruction = PushInstruction::push_char('Z');
        let state = instruction.perform(state).unwrap();
        assert_eq!(*state.stack::<char>().top().unwrap(), 'Z');
    }

    fn all_instructions() -> Vec<CharInstruction> {
        CharInstruction::iter().collect()
    }

    #[proptest]
    fn ops_do_not_crash(
        #[strategy(proptest::sample::select(all_instructions()))] instr: CharInstruction,
        #[any] c: char,
        #[any] b: bool,
        #[any] i: i64,
        #[any] f: f64,
    ) {
        let state = PushState::builder()
            .with_max_stack_size(4)
            .with_no_program()
            .with_char_values([c, c])
            .unwrap()
            .with_bool_values([b])
            .unwrap()
            .with_int_values([i])
            .unwrap()
            .with_float_values([OrderedFloat(f)])
            .unwrap()
            .with_instruction_step_limit(1_000)
            .build();
        instr.perform(state).unwrap();
    }
}
