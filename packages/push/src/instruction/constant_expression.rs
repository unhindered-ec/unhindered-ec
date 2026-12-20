use ordered_float::OrderedFloat;

use crate::{
    instruction::{Instruction, Perform, common::PushValue},
    push_vm::{HasStack, stack::StackError},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConstantExpression {
    Int(PushValue<i64>),
    Float(PushValue<OrderedFloat<f64>>),
    Bool(PushValue<bool>),
    Char(PushValue<char>),
}

impl Instruction for ConstantExpression {}

impl<S> Perform<S> for ConstantExpression
where
    S: Clone + HasStack<i64> + HasStack<OrderedFloat<f64>> + HasStack<bool> + HasStack<char>,
{
    type Error = StackError;

    fn perform(&self, state: S) -> crate::error::InstructionResult<S, Self::Error> {
        match self {
            Self::Int(push_value) => push_value.perform(state),
            Self::Float(push_value) => push_value.perform(state),
            Self::Bool(push_value) => push_value.perform(state),
            Self::Char(push_value) => push_value.perform(state),
        }
    }
}

impl From<PushValue<i64>> for ConstantExpression {
    fn from(value: PushValue<i64>) -> Self {
        Self::Int(value)
    }
}

impl From<PushValue<OrderedFloat<f64>>> for ConstantExpression {
    fn from(value: PushValue<OrderedFloat<f64>>) -> Self {
        Self::Float(value)
    }
}

impl From<PushValue<bool>> for ConstantExpression {
    fn from(value: PushValue<bool>) -> Self {
        Self::Bool(value)
    }
}

impl From<PushValue<char>> for ConstantExpression {
    fn from(value: PushValue<char>) -> Self {
        Self::Char(value)
    }
}
