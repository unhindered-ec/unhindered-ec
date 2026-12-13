use std::fmt::{Debug, Display};

use miette::Diagnostic;
use thiserror::Error;

/// A standard error type for generation identifier overflows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("Generation identifier overflowed at {0}")]
pub struct GenerationOverflowError<I>(I);

impl<I> GenerationOverflowError<I> {
    /// Creates an overflow error with the identifier that could not be
    /// advanced.
    pub const fn new(id: I) -> Self {
        Self(id)
    }
}

impl<I> Diagnostic for GenerationOverflowError<I> where I: Debug + Display {}
