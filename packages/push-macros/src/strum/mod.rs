use darling::FromDeriveInput;

mod format_string;
mod parsing;
mod printing;

#[expect(clippy::needless_pass_by_value, reason = "signature is set by darling")]
pub fn flatten_enum_iter(input: syn::DeriveInput) -> manyhow::Result {
    printing::derive_enum_iter(&parsing::Enum::from_derive_input(&input)?)
}

#[expect(clippy::needless_pass_by_value, reason = "signature is set by darling")]
pub fn display(input: syn::DeriveInput) -> manyhow::Result {
    printing::derive_display(&parsing::Enum::from_derive_input(&input)?)
}
