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

use super::{Instruction, PushInstruction, instruction_error::PushInstructionError};
use crate::{
    error::{InstructionResult, MapInstructionError},
    instruction::Perform,
    push_vm::HasStack,
};

/// The variants of `CharInstruction` represent all the instructions that are
/// available the primarily act on the character stack.
#[derive(Debug, strum_macros::Display, Copy, Clone, PartialEq, Eq, EnumIter)]
#[non_exhaustive]
#[must_use]
pub enum CharInstruction {
    /// Push a character onto the character stack
    ///
    /// This is typically used to push constant values or input values
    /// onto the character stack.
    #[strum(to_string = "Push({0})")]
    Push(char),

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
    /// and `false` otherwise. This does *not* consumer the value
    /// at the top of the character stack, i.e., it is still there
    /// unchanged after this instruction is performed.
    IsAlphabeticNonConsuming(IsAlphabeticNonConsuming),

    /// Take the top of the character stack, and push a boolean
    /// onto the bool stack that is true if that character was
    /// a digit, and false otherwise.
    IsAsciiDigit(IsAsciiDigit),

    /// Push a boolean onto the bool stack that is `true` if the
    /// character at the top of the character stack is a digit,
    /// and `false` otherwise. This does *not* consumer the value
    /// at the top of the character stack, i.e., it is still there
    /// unchanged after this instruction is performed.
    IsAsciiDigitNonConsuming(IsAsciiDigitNonConsuming),

    /// Take the top of the character stack, and push a boolean
    /// onto the bool stack that is true if that character was
    /// whitespace, and false otherwise.
    IsWhitespace(IsWhitespace),

    /// Push a boolean onto the bool stack that is `true` if the
    /// character at the top of the character stack is whitespace,
    /// and `false` otherwise. This does *not* consumer the value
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

impl From<CharInstruction> for PushInstruction {
    fn from(instr: CharInstruction) -> Self {
        Self::CharInstruction(instr)
    }
}

impl Instruction for CharInstruction {}

impl<S> Perform<S> for CharInstruction
where
    S: Clone + HasStack<char> + HasStack<bool> + HasStack<i64> + HasStack<OrderedFloat<f64>>,
{
    type Error = PushInstructionError;

    fn perform(&self, state: S) -> InstructionResult<S, Self::Error> {
        match self {
            Self::Push(c) => state.with_push(*c).map_err_into(),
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
