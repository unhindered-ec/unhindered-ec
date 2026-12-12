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
