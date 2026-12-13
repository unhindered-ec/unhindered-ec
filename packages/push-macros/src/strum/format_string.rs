#![allow(
    dead_code,
    reason = "This is intended to be pretty generic and might make sense to publish as a \
              standalone crate after some time"
)]

use proc_macro2::Span;
use syn::{Ident, Index, Member};

#[derive(Debug, Clone)]
pub struct FormatString {
    pub str: syn::LitStr,
    pub placeholders: Vec<Placeholder>,
}

impl TryFrom<syn::LitStr> for FormatString {
    type Error = syn::Error;

    fn try_from(str: syn::LitStr) -> syn::Result<Self> {
        Self::parse(str)
    }
}

impl syn::parse::Parse for FormatString {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        input.parse::<syn::LitStr>()?.try_into()
    }
}

impl quote::ToTokens for FormatString {
    fn to_tokens(&self, tokens: &mut proc_macro2::TokenStream) {
        self.str.to_tokens(tokens);
    }
}

#[derive(Debug, Clone)]
pub enum FillAlignment {
    Left,
    Right,
    Centered,
}

#[derive(Debug, Clone)]
pub struct Fill {
    pub character: char,
    pub character_span: proc_macro2::Span,
    pub alignment: FillAlignment,
    pub alignment_span: proc_macro2::Span,
}

#[derive(Debug, Clone)]
pub enum Sign {
    Plus,
    Minus,
}

#[derive(Debug, Clone)]
pub enum Count {
    Literal(usize, proc_macro2::Span),
    Argument(Member),
}

#[derive(Debug, Clone)]
pub struct Placeholder {
    pub arg: syn::Member,
    pub fill: Option<Fill>,
    pub sign: Option<Sign>,
    pub alternate: Option<proc_macro2::Span>,
    pub zero_pad: Option<proc_macro2::Span>,
    pub width: Option<Count>,
    pub precision: Option<Count>,
    pub format_trait: FormatTrait,
    pub format_trait_span: Option<proc_macro2::Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatTrait {
    Display,  // ``
    Debug,    // `?`, `x?`, `X?`
    LowerHex, // `x`
    UpperHex, // `X`
    Octal,    // `o`
    Binary,   // `b`
    LowerExp, // `e`
    UpperExp, // `E`
    Pointer,  // `p`
}

impl FormatTrait {
    fn from_type(ty: &str) -> Option<Self> {
        Some(match ty {
            "" => Self::Display,
            "?" | "x?" | "X?" => Self::Debug,
            "x" => Self::LowerHex,
            "X" => Self::UpperHex,
            "o" => Self::Octal,
            "b" => Self::Binary,
            "e" => Self::LowerExp,
            "E" => Self::UpperExp,
            "p" => Self::Pointer,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Debug => "Debug",
            Self::LowerHex => "LowerHex",
            Self::UpperHex => "UpperHex",
            Self::Octal => "Octal",
            Self::Binary => "Binary",
            Self::LowerExp => "LowerExp",
            Self::UpperExp => "UpperExp",
            Self::Pointer => "Pointer",
        }
    }

    pub fn path(self) -> syn::Path {
        let ident = syn::Ident::new(self.name(), Span::mixed_site());
        syn::parse_quote!(::core::fmt::#ident)
    }
}

impl FormatString {
    // TODO: Add substr tracking of the span
    // parsing a format specifier, placeholders are { [ident] [: [[fill]{^,<,>}]
    // [{+,-}] [{#}] [{0}] [width] [. [precision]] [type] ] }
    #[expect(clippy::too_many_lines, reason = "parsing code, difficult to split up")]
    fn parse(input: syn::LitStr) -> syn::Result<Self> {
        let span = input.span();
        let str = &input.value();

        let mut placeholders: Vec<Placeholder> = Vec::new();
        let mut implicit_numbering = 0u32;

        let unclosed_error = || {
            syn::Error::new(
                span,
                "invalid format string: expected '}' but string was terminated",
            )
        };

        let mut chars = str.char_indices().peekable();
        while let Some((mut offset, mut c)) = chars.next() {
            match c {
                '{' if chars.next_if(|&(_, c)| c == '{').is_some() => {}
                '}' if chars.next_if(|&(_, c)| c == '}').is_some() => {}
                '}' => {
                    return Err(syn::Error::new(
                        span,
                        "invalid format string: unmatched `}` found.",
                    ));
                }
                '{' => {
                    (offset, c) = chars.next().ok_or_else(unclosed_error)?;

                    //  [ident]
                    let arg_start = offset;
                    let arg = if c.is_ascii_digit() {
                        while c.is_ascii_digit() {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                        Some(Member::Unnamed(Index {
                            index: str[arg_start..offset]
                                .parse::<u16>()
                                .map_err(|_| {
                                    syn::Error::new(
                                        span,
                                        format!(
                                            "invalid format string: integer `{}` does not fit \
                                             into the type `u16`",
                                            &str[arg_start..offset]
                                        ),
                                    )
                                })?
                                .into(),
                            span,
                        }))
                    } else if c == '_' || unicode_ident::is_xid_start(c) {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        while unicode_ident::is_xid_continue(c) {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                        let name = &str[arg_start..offset];
                        if name == "_" {
                            return Err(syn::Error::new(
                                span,
                                "invalid format string: invalid argument name `_`",
                            ));
                        }
                        if name == "r" && c == '#' {
                            return Err(syn::Error::new(
                                span,
                                "invalid format string: raw identifiers are not supported",
                            ));
                        }
                        Some(Member::Named(match name {
                            "self" | "Self" | "super" | "crate" => Ident::new(name, span),
                            _ => Ident::new_raw(name, span),
                        }))
                    } else {
                        None
                    };

                    while c.is_whitespace() {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                    }

                    if c == '}' {
                        placeholders.push(Placeholder {
                            arg: arg.unwrap_or_else(|| {
                                implicit_numbering = implicit_numbering.saturating_add(1);
                                Member::Unnamed(Index {
                                    index: implicit_numbering.saturating_sub(1),
                                    span,
                                })
                            }),
                            width: None,
                            precision: None,
                            fill: None,
                            sign: None,
                            alternate: None,
                            zero_pad: None,
                            format_trait: FormatTrait::Display,
                            format_trait_span: None,
                        });
                        continue;
                    }

                    if c != ':' {
                        return Err(syn::Error::new(
                            span,
                            format!("invalid format string: expected `}}`, found `{c}`"),
                        ));
                    }
                    (offset, c) = chars.next().ok_or_else(unclosed_error)?;

                    // [[fill]align]
                    let fill_char = if chars
                        .peek()
                        .is_some_and(|&(_, c)| c == '<' || c == '^' || c == '>')
                    {
                        let fill_char = c;
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        fill_char
                    } else {
                        ' '
                    };

                    let fill = if matches!(c, '<' | '^' | '>') {
                        let fill = Some(Fill {
                            character: fill_char,
                            character_span: span,
                            alignment: match c {
                                '<' => FillAlignment::Left,
                                '^' => FillAlignment::Centered,
                                _ => FillAlignment::Right,
                            },
                            alignment_span: span,
                        });
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        fill
                    } else {
                        None
                    };

                    // [sign]
                    let sign = if c == '+' || c == '-' {
                        let sign = Some(if c == '+' { Sign::Plus } else { Sign::Minus });
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        sign
                    } else {
                        None
                    };

                    // [{#}]
                    let alternate = if c == '#' {
                        let alternate = Some(span);
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        alternate
                    } else {
                        None
                    };

                    // [{0}]

                    let zero_pad = if c == '0' && chars.peek().is_none_or(|&(_, c)| c != '$') {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        Some(span)
                    } else {
                        None
                    };

                    // [width]

                    let count_start = offset;
                    let checkpoint = (chars.clone(), offset, c);
                    let width = if c.is_ascii_digit() {
                        while c.is_ascii_digit() {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                        let digits = &str[count_start..offset];
                        let n: u16 = digits.parse().map_err(|_| {
                            syn::Error::new(
                                span,
                                format!(
                                    "invalid format string: integer `{digits}` does not fit into \
                                     the type `u16`"
                                ),
                            )
                        })?;

                        Some(if c == '$' {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            Count::Argument(Member::Unnamed(Index {
                                index: n.into(),
                                span,
                            }))
                        } else {
                            Count::Literal(n.into(), span)
                        })
                    } else if c == '_' || unicode_ident::is_xid_start(c) {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        while unicode_ident::is_xid_continue(c) {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                        let name = &str[count_start..offset];
                        if c == '$' && name != "_" {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            Some(Count::Argument(Member::Named(match name {
                                "self" | "Self" | "super" | "crate" => Ident::new(name, span),
                                _ => Ident::new_raw(name, span),
                            })))
                        } else {
                            (chars, offset, c) = checkpoint;
                            None
                        }
                    } else {
                        None
                    };

                    // [. [precision]]
                    let precision = if c == '.' {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        let count_start = offset;
                        let checkpoint = (chars.clone(), offset, c);
                        if c == '*' {
                            implicit_numbering = implicit_numbering.saturating_add(1);
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            Some(Count::Argument(Member::Unnamed(Index {
                                index: implicit_numbering.saturating_sub(1),
                                span,
                            })))
                        } else if c.is_ascii_digit() {
                            while c.is_ascii_digit() {
                                (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            }
                            let digits = &str[count_start..offset];
                            let n: u16 = digits.parse().map_err(|_| {
                                syn::Error::new(
                                    span,
                                    format!(
                                        "invalid format string: integer `{digits}` does not fit \
                                         into the type `u16`"
                                    ),
                                )
                            })?;

                            Some(if c == '$' {
                                (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                                Count::Argument(Member::Unnamed(Index {
                                    index: n.into(),
                                    span,
                                }))
                            } else {
                                Count::Literal(n.into(), span)
                            })
                        } else if c == '_' || unicode_ident::is_xid_start(c) {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            while unicode_ident::is_xid_continue(c) {
                                (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                            }
                            let name = &str[count_start..offset];
                            if c == '$' && name != "_" {
                                (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                                Some(Count::Argument(Member::Named(match name {
                                    "self" | "Self" | "super" | "crate" => Ident::new(name, span),
                                    _ => Ident::new_raw(name, span),
                                })))
                            } else {
                                (chars, offset, c) = checkpoint;
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    // [type]

                    let ty_start = offset;
                    if c == 'x' || c == 'X' {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        if c == '?' {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                    } else if c == '?' {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                    } else if c == '_' || unicode_ident::is_xid_start(c) {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        while unicode_ident::is_xid_continue(c) {
                            (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                        }
                    }
                    let ty = &str[ty_start..offset];
                    let format_trait = FormatTrait::from_type(ty).ok_or_else(|| {
                        syn::Error::new(span, format!("unknown format trait `{ty}`"))
                    })?;
                    placeholders.push(Placeholder {
                        arg: arg.unwrap_or_else(|| {
                            implicit_numbering = implicit_numbering.saturating_add(1);
                            Member::Unnamed(Index {
                                index: implicit_numbering.saturating_sub(1),
                                span,
                            })
                        }),
                        fill,
                        sign,
                        alternate,
                        zero_pad,
                        width,
                        precision,
                        format_trait,
                        format_trait_span: (!ty.is_empty()).then_some(span),
                    });

                    while c.is_whitespace() {
                        (offset, c) = chars.next().ok_or_else(unclosed_error)?;
                    }
                    if c != '}' {
                        return Err(syn::Error::new(
                            span,
                            format!("invalid format string: expected `}}`, found `{c}`"),
                        ));
                    }
                }
                _ => {}
            }
        }

        Ok(Self {
            str: input,
            placeholders,
        })
    }
}

// Tests ported from rustc's `compiler/rustc_parse_format/src/tests.rs` and the
// format-string cases in `tests/ui/fmt/*.rs`.
#[cfg(test)]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "We are literally testing the parser for those here so it is expected that they are \
              not expanded in input strings."
)]
mod test {
    use proc_macro2::Span;
    use syn::{Ident, Index, LitStr, Member};
    use test_case::test_case;

    use super::*;

    /// Compares a `Placeholder` while ignoring every span.
    #[derive(Debug)]
    struct Compare(Placeholder);

    impl PartialEq for Compare {
        fn eq(&self, other: &Self) -> bool {
            fn count_eq(a: &Count, b: &Count) -> bool {
                match (a, b) {
                    (Count::Literal(a, _), Count::Literal(b, _)) => a == b,
                    (Count::Argument(a), Count::Argument(b)) => a == b,
                    _ => false,
                }
            }
            fn opt_count_eq(a: Option<&Count>, b: Option<&Count>) -> bool {
                match (a, b) {
                    (Some(a), Some(b)) => count_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
            }

            let (a, b) = (&self.0, &other.0);
            a.arg == b.arg
                && match (&a.fill, &b.fill) {
                    (Some(a), Some(b)) => {
                        a.character == b.character
                            && std::mem::discriminant(&a.alignment)
                                == std::mem::discriminant(&b.alignment)
                    }
                    (None, None) => true,
                    _ => false,
                }
                && a.sign.as_ref().map(std::mem::discriminant)
                    == b.sign.as_ref().map(std::mem::discriminant)
                && a.alternate.is_some() == b.alternate.is_some()
                && a.zero_pad.is_some() == b.zero_pad.is_some()
                && opt_count_eq(a.width.as_ref(), b.width.as_ref())
                && opt_count_eq(a.precision.as_ref(), b.precision.as_ref())
                && a.format_trait == b.format_trait
                && a.format_trait_span.is_some() == b.format_trait_span.is_some()
        }
    }

    // -----------------------------------------------------------------------
    // Parse errors
    // -----------------------------------------------------------------------

    // rustc_parse_format/src/tests.rs
    #[test_case("{", "invalid format string: expected '}' but string was terminated" ; "invalid01")]
    #[test_case("}", "invalid format string: unmatched `}` found." ; "invalid02")]
    #[test_case("{3a}", "invalid format string: expected `}`, found `a`" ; "invalid04")]
    #[test_case("{:|}", "invalid format string: expected `}`, found `|`" ; "invalid05")]
    #[test_case("{:>>>}", "invalid format string: expected `}`, found `>`" ; "invalid06")]
    #[test_case(
        "{18446744073709551616}",
        "invalid format string: integer `18446744073709551616` does not fit into the type `u16`"
        ; "invalid_position"
    )]
    #[test_case(
        "{:18446744073709551616}",
        "invalid format string: integer `18446744073709551616` does not fit into the type `u16`"
        ; "invalid_width"
    )]
    #[test_case(
        "{:.18446744073709551616}",
        "invalid format string: integer `18446744073709551616` does not fit into the type `u16`"
        ; "invalid_precision"
    )]
    #[test_case("{\t", "invalid format string: expected '}' but string was terminated" ; "format_open_brace_tab")]
    // rustc's parser accepts unknown types and rejects them later; this one rejects them at once.
    #[test_case("{3:*<abcd}", "unknown format trait `abcd`" ; "format_align_fill_unknown_type")]
    // Accepted by rustc's `ParseMode::Diagnostic` only.
    #[test_case("{thing:blah}", "unknown format trait `blah`" ; "diagnostic_format_flags")]
    #[test_case("{+}", "invalid format string: expected `}`, found `+`" ; "format_plus_sign_missing_colon")]
    // tests/ui/fmt/format-string-error.rs
    #[test_case("{_}", "invalid format string: invalid argument name `_`" ; "ui_underscore_arg")]
    #[test_case("{a:_}", "unknown format trait `_`" ; "ui_underscore_width")]
    #[test_case("{a:._$}", "unknown format trait `_`" ; "ui_underscore_precision")]
    #[test_case("{\\}", "invalid format string: expected `}`, found `\\`" ; "ui_backslash")]
    #[test_case("\n\n\n{\n\n\n", "invalid format string: expected '}' but string was terminated" ; "ui_unclosed_newlines")]
    #[test_case("\n\n\n\n\t{", "invalid format string: expected '}' but string was terminated" ; "ui_unclosed_raw")]
    #[test_case("\n\n\n\n\t{\n\n", "invalid format string: expected '}' but string was terminated" ; "ui_unclosed_raw_trailing")]
    #[test_case("\n\n\n\n\t}\n\n", "invalid format string: unmatched `}` found." ; "ui_unmatched_raw")]
    // tests/ui/fmt/format-string-error-2.rs
    #[test_case("{\n    a", "invalid format string: expected `}`, found `a`" ; "ui2_newline_then_name")]
    #[test_case("{ \n\n    e", "invalid format string: expected `}`, found `e`" ; "ui2_whitespace_then_name")]
    #[test_case("\n    {\n    a", "invalid format string: expected `}`, found `a`" ; "ui2_indented")]
    #[test_case("\n    {\n    a\n    ", "invalid format string: expected `}`, found `a`" ; "ui2_indented_trailing")]
    #[test_case("\n    {\n    asdf}\n    ", "invalid format string: expected `}`, found `a`" ; "ui2_whitespace_before_name")]
    #[test_case("{}\u{8} {", "invalid format string: expected '}' but string was terminated" ; "ui2_escaped_brace")]
    #[test_case(r"\x7B}\u{8} {", "invalid format string: unmatched `}` found." ; "ui2_raw_escapes")]
    #[test_case("{x?}, world!", "invalid format string: expected `}`, found `?`" ; "ui2_debug_without_colon")]
    #[test_case("{x,}, world!", "invalid format string: expected `}`, found `,`" ; "ui2_python_grouping")]
    #[test_case("{x=}", "invalid format string: expected `}`, found `=`" ; "ui2_python_debug")]
    // tests/ui/fmt/format-string-wrong-order.rs
    #[test_case("{?:}", "invalid format string: expected `}`, found `?`" ; "order_debug_before_colon")]
    #[test_case("{?:bar}", "invalid format string: expected `}`, found `?`" ; "order_debug_before_name")]
    #[test_case("{?:?}", "invalid format string: expected `}`, found `?`" ; "order_debug_debug")]
    #[test_case("{??}", "invalid format string: expected `}`, found `?`" ; "order_double_debug")]
    #[test_case("{?;bar}", "invalid format string: expected `}`, found `?`" ; "order_semicolon")]
    #[test_case("{?:#?}", "invalid format string: expected `}`, found `?`" ; "order_debug_alternate")]
    #[test_case("Hello {<5:}!", "invalid format string: expected `}`, found `<`" ; "order_align_left")]
    #[test_case("Hello {^5:}!", "invalid format string: expected `}`, found `^`" ; "order_align_center")]
    #[test_case("Hello {>5:}!", "invalid format string: expected `}`, found `>`" ; "order_align_right")]
    #[test_case("{0:#X>18}", "invalid format string: expected `}`, found `>`" ; "order_fill_after_type")]
    #[test_case("{+:}", "invalid format string: expected `}`, found `+`" ; "order_sign_before_colon")]
    #[test_case("{bar+:}", "invalid format string: expected `}`, found `+`" ; "order_sign_after_name")]
    #[test_case("{:?#}", "invalid format string: expected `}`, found `#`" ; "order_alternate_after_debug")]
    #[test_case("{:?x}", "invalid format string: expected `}`, found `x`" ; "order_hex_after_debug")]
    #[test_case("{:?X}", "invalid format string: expected `}`, found `X`" ; "order_upper_hex_after_debug")]
    // tests/ui/fmt/raw-idents.rs (concat!("{r#", "type}") and "{\x72\x23type:?}" give the same
    // values)
    #[test_case("It is {r#type}", "invalid format string: raw identifiers are not supported" ; "raw_ident")]
    #[test_case("{r#type:?}", "invalid format string: raw identifiers are not supported" ; "raw_ident_with_spec")]
    // tests/ui/fmt/closing-brace-as-fill.rs: `}` is a fill char because `<` follows it.
    #[test_case("Hello, world! {0:}<3", "invalid format string: expected '}' but string was terminated" ; "closing_brace_as_fill")]
    // tests/ui/fmt/ifmt-unknown-trait.rs
    #[test_case("{:notimplemented}", "unknown format trait `notimplemented`" ; "unknown_trait")]
    // u16 limits
    #[test_case("{65536}", "invalid format string: integer `65536` does not fit into the type `u16`" ; "u16_position")]
    #[test_case("{:65536}", "invalid format string: integer `65536` does not fit into the type `u16`" ; "u16_width")]
    #[test_case("{:.65536}", "invalid format string: integer `65536` does not fit into the type `u16`" ; "u16_precision")]
    #[test_case("{:65536$}", "invalid format string: integer `65536` does not fit into the type `u16`" ; "u16_width_arg")]
    #[test_case("{:.65536$}", "invalid format string: integer `65536` does not fit into the type `u16`" ; "u16_precision_arg")]
    // misc
    #[test_case("{:_$}", "unknown format trait `_`" ; "underscore_named_count")]
    #[test_case("{·}", "invalid format string: expected `}`, found `·`" ; "xid_continue_not_start")]
    #[test_case("{: x}", "invalid format string: expected `}`, found `x`" ; "whitespace_before_type")]
    #[test_case("{:x ?}", "invalid format string: expected `}`, found `?`" ; "whitespace_inside_type")]
    #[test_case("{{}", "invalid format string: unmatched `}` found." ; "escape_then_close")]
    #[test_case("}}}", "invalid format string: unmatched `}` found." ; "triple_close")]
    #[test_case("{}}", "invalid format string: unmatched `}` found." ; "placeholder_then_close")]
    // A string ending partway through a placeholder must report it as unclosed.
    #[test_case("{3", "invalid format string: expected '}' but string was terminated" ; "eof_position")]
    #[test_case("{name", "invalid format string: expected '}' but string was terminated" ; "eof_name")]
    #[test_case("{0 ", "invalid format string: expected '}' but string was terminated" ; "eof_whitespace_after_arg")]
    #[test_case("{:", "invalid format string: expected '}' but string was terminated" ; "eof_colon")]
    #[test_case("{:>", "invalid format string: expected '}' but string was terminated" ; "eof_align")]
    #[test_case("{:+", "invalid format string: expected '}' but string was terminated" ; "eof_sign")]
    #[test_case("{:#", "invalid format string: expected '}' but string was terminated" ; "eof_alternate")]
    #[test_case("{:0", "invalid format string: expected '}' but string was terminated" ; "eof_zero")]
    #[test_case("{:10", "invalid format string: expected '}' but string was terminated" ; "eof_width")]
    #[test_case("{:10$", "invalid format string: expected '}' but string was terminated" ; "eof_width_arg")]
    #[test_case("{:a", "invalid format string: expected '}' but string was terminated" ; "eof_width_name_or_type")]
    #[test_case("{:a$", "invalid format string: expected '}' but string was terminated" ; "eof_width_named")]
    #[test_case("{:.", "invalid format string: expected '}' but string was terminated" ; "eof_dot")]
    #[test_case("{:.5", "invalid format string: expected '}' but string was terminated" ; "eof_precision")]
    #[test_case("{:.5$", "invalid format string: expected '}' but string was terminated" ; "eof_precision_arg")]
    #[test_case("{:.*", "invalid format string: expected '}' but string was terminated" ; "eof_precision_star")]
    #[test_case("{:x", "invalid format string: expected '}' but string was terminated" ; "eof_type")]
    #[test_case("{:x?", "invalid format string: expected '}' but string was terminated" ; "eof_debug_hex")]
    #[test_case("{:?", "invalid format string: expected '}' but string was terminated" ; "eof_debug")]
    #[test_case("{:x ", "invalid format string: expected '}' but string was terminated" ; "eof_whitespace_after_type")]
    fn parse_error(input: &str, expected: &str) {
        let err = FormatString::parse(LitStr::new(input, Span::call_site())).unwrap_err();
        assert_eq!(err.to_string(), expected);
    }

    // -----------------------------------------------------------------------
    // Strings without placeholders
    // -----------------------------------------------------------------------

    // rustc: simple
    #[test_case("asdf" ; "literal")]
    #[test_case("a{{b" ; "escaped_open")]
    #[test_case("a}}b" ; "escaped_close")]
    #[test_case("a}}" ; "escaped_close_end")]
    #[test_case("}}" ; "only_escaped_close")]
    #[test_case("\\}}" ; "backslash_escaped_close")]
    #[test_case("" ; "empty")]
    #[test_case("{{}}" ; "escaped_pair")]
    fn no_placeholders(input: &str) {
        let fmt = FormatString::parse(LitStr::new(input, Span::call_site())).unwrap();
        assert!(fmt.placeholders.is_empty());
    }

    // -----------------------------------------------------------------------
    // A single `{}` equivalent
    // -----------------------------------------------------------------------

    #[test_case("{}" ; "format_empty")]
    #[test_case("\t{}" ; "format_tab_empty")]
    #[test_case("{ }" ; "format_whitespace_1")]
    #[test_case("{  }" ; "format_whitespace_2")]
    // format-string-error-2.rs: rustc parses this and only complains about the missing argument.
    #[test_case("fn main() {\n\n}" ; "ui2_fn_main")]
    #[test_case("{{{}}}" ; "escapes_around_placeholder")]
    #[test_case("{{{0}" ; "escape_before_explicit")]
    // rustc_parse_format also accepts a bare `.` (precision: CountImplied).
    #[test_case("{:.}" ; "precision_without_count")]
    fn single_implicit_placeholder(input: &str) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // -----------------------------------------------------------------------
    // Named arguments
    // -----------------------------------------------------------------------

    #[test_case("{name}", "name" ; "format_named")]
    #[test_case("assertion `left {op} right` failed", "op" ; "format_raw")]
    #[test_case("\n    {asdf\n    }\n    ", "asdf" ; "ui2_whitespace_after_name")]
    // raw-idents.rs: keywords are fine as names.
    #[test_case("{type}", "type" ; "keyword_type")]
    #[test_case("{let}", "let" ; "keyword_let")]
    #[test_case("{ñ}", "ñ" ; "unicode_latin")]
    #[test_case("{_x}", "_x" ; "leading_underscore")]
    #[test_case("{日本}", "日本" ; "unicode_cjk")]
    fn named_argument(input: &str, name: &str) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Named(Ident::new_raw(name, span)),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // `Ident::new_raw` panics for these, so they must stay plain idents.
    #[test_case("self")]
    #[test_case("Self")]
    #[test_case("super")]
    #[test_case("crate")]
    fn keyword_name_that_cannot_be_raw(kw: &str) {
        let str = LitStr::new(&format!("{{{kw}}}"), Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Named(Ident::new(kw, span)),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn keyword_counts_that_cannot_be_raw() {
        let str = LitStr::new("{:self$.Self$}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Named(Ident::new("self", span)))),
                    precision: Some(Count::Argument(Member::Named(Ident::new("Self", span)))),
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // -----------------------------------------------------------------------
    // Format traits
    // -----------------------------------------------------------------------

    #[test_case("{:?}", FormatTrait::Debug ; "debug")]
    #[test_case("{:x?}", FormatTrait::Debug ; "debug_lower_hex")]
    #[test_case("{:X?}", FormatTrait::Debug ; "debug_upper_hex")]
    #[test_case("{:x}", FormatTrait::LowerHex ; "lower_hex")]
    #[test_case("{:X}", FormatTrait::UpperHex ; "upper_hex")]
    #[test_case("{:o}", FormatTrait::Octal ; "octal")]
    #[test_case("{:b}", FormatTrait::Binary ; "binary")]
    #[test_case("{:e}", FormatTrait::LowerExp ; "lower_exp")]
    #[test_case("{:E}", FormatTrait::UpperExp ; "upper_exp")]
    #[test_case("{:p}", FormatTrait::Pointer ; "pointer")]
    #[test_case("{:x }", FormatTrait::LowerHex ; "whitespace_after_type")]
    // `.` followed by an identifier without `$` is an empty precision and then the type.
    #[test_case("{:.e}", FormatTrait::LowerExp ; "dot_then_type")]
    #[test_case("{:.x?}", FormatTrait::Debug ; "dot_then_debug_hex")]
    fn format_trait(input: &str, format_trait: FormatTrait) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test_case(FormatTrait::Display, "Display")]
    #[test_case(FormatTrait::Debug, "Debug")]
    #[test_case(FormatTrait::LowerHex, "LowerHex")]
    #[test_case(FormatTrait::UpperHex, "UpperHex")]
    #[test_case(FormatTrait::Octal, "Octal")]
    #[test_case(FormatTrait::Binary, "Binary")]
    #[test_case(FormatTrait::LowerExp, "LowerExp")]
    #[test_case(FormatTrait::UpperExp, "UpperExp")]
    #[test_case(FormatTrait::Pointer, "Pointer")]
    fn format_trait_name_and_path(format_trait: FormatTrait, name: &str) {
        assert_eq!(format_trait.name(), name);
        let path = format_trait.path();
        assert_eq!(
            quote::quote!(#path).to_string(),
            format!(":: core :: fmt :: {name}")
        );
    }

    // -----------------------------------------------------------------------
    // Fill / alignment
    // -----------------------------------------------------------------------

    #[test_case('é' ; "multibyte")]
    #[test_case('😀' ; "emoji")]
    #[test_case('{' ; "open_brace")]
    #[test_case('}' ; "close_brace")]
    #[test_case('<' ; "left")]
    #[test_case('^' ; "center")]
    #[test_case('>' ; "right")]
    #[test_case(':' ; "colon")]
    #[test_case('$' ; "dollar")]
    #[test_case('.' ; "dot")]
    #[test_case(' ' ; "space")]
    fn fill_character(character: char) {
        let str = LitStr::new(&format!("{{:{character}^9}}"), Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: Some(Fill {
                        character,
                        character_span: span,
                        alignment: FillAlignment::Centered,
                        alignment_span: span,
                    }),
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Literal(9, span)),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test_case("{:<}", FillAlignment::Left ; "left")]
    #[test_case("{:^}", FillAlignment::Centered ; "center")]
    #[test_case("{:>}", FillAlignment::Right ; "right")]
    fn alignment_without_fill(input: &str, alignment: FillAlignment) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: Some(Fill {
                        character: ' ',
                        character_span: span,
                        alignment,
                        alignment_span: span,
                    }),
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // -----------------------------------------------------------------------
    // rustc_parse_format/src/tests.rs: structural cases
    // -----------------------------------------------------------------------

    #[test_case("{3}" ; "format_position")]
    #[test_case("{3:}" ; "format_position_nothing_else")]
    fn format_position(input: &str) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 3, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn format_named_space_nothing() {
        // A named argument does not consume an implicit position.
        let str = LitStr::new("{name} {}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(fmt.placeholders.into_iter().map(Compare).eq([
            Compare(Placeholder {
                arg: Member::Named(Ident::new_raw("name", span)),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 0, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
        ]));
    }

    #[test_case("{3:x}" ; "format_type")]
    #[test_case("abcd {3:x} efg" ; "format_mixture")]
    fn format_type(input: &str) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 3, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test_case("{3:>}", ' ', FillAlignment::Right ; "right_no_fill")]
    #[test_case("{3:0<}", '0', FillAlignment::Left ; "zero_fill_left")]
    fn format_align_fill(input: &str, character: char, alignment: FillAlignment) {
        let str = LitStr::new(input, Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 3, span }),
                    fill: Some(Fill {
                        character,
                        character_span: span,
                        alignment,
                        alignment_span: span,
                    }),
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn format_counts_width_literal() {
        let str = LitStr::new("{:10x}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Literal(10, span)),
                    precision: None,
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_width_arg_precision_literal() {
        let str = LitStr::new("{:10$.10x}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Unnamed(Index { index: 10, span }))),
                    precision: Some(Count::Literal(10, span)),
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_zero_dollar_is_width_arg() {
        // `0$` is a width parameter, not the zero flag.
        let str = LitStr::new("{1:0$.10x}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 1, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Unnamed(Index { index: 0, span }))),
                    precision: Some(Count::Literal(10, span)),
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_precision_star() {
        // `.*` takes the next implicit argument *before* the value itself.
        let str = LitStr::new("{:.*x}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 1, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: Some(Count::Argument(Member::Unnamed(Index { index: 0, span }))),
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_precision_arg() {
        let str = LitStr::new("{:.10$x}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: Some(Count::Argument(Member::Unnamed(Index { index: 10, span }))),
                    format_trait: FormatTrait::LowerHex,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_named() {
        let str = LitStr::new("{:a$.b$?}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Named(Ident::new_raw("a", span)))),
                    precision: Some(Count::Argument(Member::Named(Ident::new_raw("b", span)))),
                    format_trait: FormatTrait::Debug,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn format_counts_precision_literal() {
        let str = LitStr::new("{:.4}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: Some(Count::Literal(4, span)),
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn format_flags_minus() {
        let str = LitStr::new("{:-}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: Some(Sign::Minus),
                    alternate: None,
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn format_flags_plus_alternate() {
        let str = LitStr::new("{:+#}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: Some(Sign::Plus),
                    alternate: Some(span),
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // -----------------------------------------------------------------------
    // tests/ui/fmt
    // -----------------------------------------------------------------------

    #[test]
    fn ui_three_implicit() {
        // format-string-error.rs: `println!("{} {} {}", 1, 2);`
        let str = LitStr::new("{} {} {}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(fmt.placeholders.into_iter().map(Compare).eq([
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 0, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 1, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 2, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
        ]));
    }

    #[test]
    fn ui_closing_brace_as_fill_when_closed() {
        // closing-brace-as-fill.rs: `}` works as a fill once the placeholder is
        // closed.
        let str = LitStr::new("{0:}<3}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: Some(Fill {
                        character: '}',
                        character_span: span,
                        alignment: FillAlignment::Left,
                        alignment_span: span,
                    }),
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Literal(3, span)),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    // -----------------------------------------------------------------------
    // Extra coverage derived from rustc_parse_format's `format()` / `count()`
    // -----------------------------------------------------------------------

    #[test]
    fn u16_max() {
        let str = LitStr::new("{65535:65535.65535}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 65535, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Literal(65535, span)),
                    precision: Some(Count::Literal(65535, span)),
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn zero_flag_alone() {
        let str = LitStr::new("{:0}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: Some(span),
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn zero_flag_with_width_and_precision() {
        let str = LitStr::new("{:08.3}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: Some(span),
                    width: Some(Count::Literal(8, span)),
                    precision: Some(Count::Literal(3, span)),
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn zero_flag_then_zero_dollar_width() {
        let str = LitStr::new("{:00$}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: Some(span),
                    width: Some(Count::Argument(Member::Unnamed(Index { index: 0, span }))),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn zero_dollar_is_not_zero_flag() {
        let str = LitStr::new("{:0$}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Unnamed(Index { index: 0, span }))),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn zero_fill_is_not_zero_flag() {
        let str = LitStr::new("{:0>5}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: Some(Fill {
                        character: '0',
                        character_span: span,
                        alignment: FillAlignment::Right,
                        alignment_span: span,
                    }),
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Literal(5, span)),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn full_spec_in_order() {
        // [[fill]align][sign][#][0][width][.precision][type]
        let str = LitStr::new("{x:*^+#012.5e}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Named(Ident::new_raw("x", span)),
                    fill: Some(Fill {
                        character: '*',
                        character_span: span,
                        alignment: FillAlignment::Centered,
                        alignment_span: span,
                    }),
                    sign: Some(Sign::Plus),
                    alternate: Some(span),
                    zero_pad: Some(span),
                    width: Some(Count::Literal(12, span)),
                    precision: Some(Count::Literal(5, span)),
                    format_trait: FormatTrait::LowerExp,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn alternate_debug() {
        let str = LitStr::new("{:#?}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: Some(span),
                    zero_pad: None,
                    width: None,
                    precision: None,
                    format_trait: FormatTrait::Debug,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn named_width_without_type() {
        // An identifier followed by `$` is a count, otherwise it is the type.
        let str = LitStr::new("{:x$}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Named(Ident::new_raw("x", span)))),
                    precision: None,
                    format_trait: FormatTrait::Display,
                    format_trait_span: None,
                })])
        );
    }

    #[test]
    fn named_width_and_precision_with_type() {
        let str = LitStr::new("{:width$.prec$e}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(
            fmt.placeholders
                .into_iter()
                .map(Compare)
                .eq([Compare(Placeholder {
                    arg: Member::Unnamed(Index { index: 0, span }),
                    fill: None,
                    sign: None,
                    alternate: None,
                    zero_pad: None,
                    width: Some(Count::Argument(Member::Named(Ident::new_raw(
                        "width", span
                    )))),
                    precision: Some(Count::Argument(Member::Named(Ident::new_raw("prec", span)))),
                    format_trait: FormatTrait::LowerExp,
                    format_trait_span: Some(span),
                })])
        );
    }

    #[test]
    fn implicit_numbering() {
        // Explicit positions and names don't advance the implicit counter,
        // `.*` does (before the value's own implicit position).
        let str = LitStr::new("{} {0} {a} {} {:.*} {1:.*} {}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(fmt.placeholders.into_iter().map(Compare).eq([
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 0, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 0, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Named(Ident::new_raw("a", span)),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 1, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 3, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: Some(Count::Argument(Member::Unnamed(Index { index: 2, span }))),
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 1, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: Some(Count::Argument(Member::Unnamed(Index { index: 4, span }))),
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 5, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
        ]));
    }

    #[test]
    fn whitespace_before_close() {
        let str = LitStr::new("{0 } {a\t\n}", Span::call_site());
        let span = str.span();
        let fmt = FormatString::parse(str).unwrap();
        assert!(fmt.placeholders.into_iter().map(Compare).eq([
            Compare(Placeholder {
                arg: Member::Unnamed(Index { index: 0, span }),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
            Compare(Placeholder {
                arg: Member::Named(Ident::new_raw("a", span)),
                fill: None,
                sign: None,
                alternate: None,
                zero_pad: None,
                width: None,
                precision: None,
                format_trait: FormatTrait::Display,
                format_trait_span: None,
            }),
        ]));
    }
}
