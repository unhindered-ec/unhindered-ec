#![cfg(test)]

//! Checks that `iter()` on each typed instruction enum gives the stack
//! instructions and the type-specific instructions (issue #530).
//!
//! The enums are `#[non_exhaustive]`, so these tests check only that
//! `iter()` contains at least the listed instructions. They do not check
//! the order, the count, or the `Display` text.

use push::{
    instruction::{
        BoolInstruction, CharInstruction, ExecInstruction, FloatInstruction, IntInstruction,
        PushInstruction,
    },
    push_vm::program::PushProgram,
};
use strum::IntoEnumIterator;

#[test]
fn bool_iter_contains_stack_and_bool_instructions() {
    let all: Vec<_> = BoolInstruction::iter().collect();
    assert!(all.contains(&BoolInstruction::pop()));
    assert!(all.contains(&BoolInstruction::push(false)));
    assert!(all.contains(&BoolInstruction::dup()));
    assert!(all.contains(&BoolInstruction::swap()));
    assert!(all.contains(&BoolInstruction::is_empty()));
    assert!(all.contains(&BoolInstruction::stack_depth()));
    assert!(all.contains(&BoolInstruction::flush()));
    assert!(all.contains(&BoolInstruction::print()));
    assert!(all.contains(&BoolInstruction::println()));
    assert!(all.contains(&BoolInstruction::not()));
}

#[test]
fn char_iter_contains_stack_and_char_instructions() {
    let all: Vec<_> = CharInstruction::iter().collect();
    assert!(all.contains(&CharInstruction::pop()));
    assert!(all.contains(&CharInstruction::push('\0')));
    assert!(all.contains(&CharInstruction::dup()));
    assert!(all.contains(&CharInstruction::swap()));
    assert!(all.contains(&CharInstruction::is_empty()));
    assert!(all.contains(&CharInstruction::stack_depth()));
    assert!(all.contains(&CharInstruction::flush()));
    assert!(all.contains(&CharInstruction::print()));
    assert!(all.contains(&CharInstruction::print_ln()));
    assert!(all.contains(&CharInstruction::ascii_from_wrapping_integer()));
    assert!(all.contains(&CharInstruction::ascii_from_wrapping_float()));
    assert!(all.contains(&CharInstruction::is_alphabetic()));
    assert!(all.contains(&CharInstruction::is_alphabetic_non_consuming()));
    assert!(all.contains(&CharInstruction::is_ascii_digit()));
    assert!(all.contains(&CharInstruction::is_ascii_digit_non_consuming()));
    assert!(all.contains(&CharInstruction::is_whitespace()));
    assert!(all.contains(&CharInstruction::is_whitespace_non_consuming()));
    assert!(all.contains(&CharInstruction::to_ascii_lowercase()));
    assert!(all.contains(&CharInstruction::to_ascii_uppercase()));
}

#[test]
fn int_iter_contains_stack_and_int_instructions() {
    let all: Vec<_> = IntInstruction::iter().collect();
    assert!(all.contains(&IntInstruction::pop()));
    assert!(all.contains(&IntInstruction::push(0)));
    assert!(all.contains(&IntInstruction::dup()));
    assert!(all.contains(&IntInstruction::swap()));
    assert!(all.contains(&IntInstruction::is_empty()));
    assert!(all.contains(&IntInstruction::stack_depth()));
    assert!(all.contains(&IntInstruction::flush()));
    assert!(all.contains(&IntInstruction::print()));
    assert!(all.contains(&IntInstruction::print_ln()));
    assert!(all.contains(&IntInstruction::add()));
}

#[test]
fn float_iter_contains_stack_and_float_instructions() {
    let all: Vec<_> = FloatInstruction::iter().collect();
    assert!(all.contains(&FloatInstruction::pop()));
    assert!(all.contains(&FloatInstruction::push(0.0)));
    assert!(all.contains(&FloatInstruction::dup()));
    assert!(all.contains(&FloatInstruction::swap()));
    assert!(all.contains(&FloatInstruction::is_empty()));
    assert!(all.contains(&FloatInstruction::stack_depth()));
    assert!(all.contains(&FloatInstruction::flush()));
    assert!(all.contains(&FloatInstruction::print()));
    assert!(all.contains(&FloatInstruction::print_ln()));
    assert!(all.contains(&FloatInstruction::add()));
}

#[test]
fn exec_iter_contains_stack_and_exec_instructions() {
    let all: Vec<_> = ExecInstruction::<PushInstruction>::iter().collect();
    assert!(all.contains(&ExecInstruction::pop()));
    assert!(all.contains(&ExecInstruction::push(PushProgram::Block(vec![]))));
    assert!(all.contains(&ExecInstruction::dup()));
    assert!(all.contains(&ExecInstruction::swap()));
    assert!(all.contains(&ExecInstruction::is_empty()));
    assert!(all.contains(&ExecInstruction::stack_depth()));
    assert!(all.contains(&ExecInstruction::flush()));
    assert!(all.contains(&ExecInstruction::noop()));
}
