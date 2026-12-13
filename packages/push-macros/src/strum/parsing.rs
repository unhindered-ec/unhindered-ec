#![expect(
    clippy::option_if_let_else,
    reason = "Inside darling macro output; should be a  clippy bug that this triggers"
)]
use std::collections::{HashMap, HashSet};

use darling::{
    Error, FromDeriveInput, FromField, FromMeta, FromVariant, Result,
    ast::{Data, Fields},
    util::Flag,
};
use itertools::{Either, Itertools};
use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, quote};
use syn::{
    Expr, ExprLit, Generics, Ident, Lit, LitStr, Member, Meta, MetaNameValue, Path, Token, Type,
    Visibility, WherePredicate,
    ext::IdentExt,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

use super::format_string::{Count, FormatString, Placeholder};

#[derive(Debug, FromDeriveInput)]
#[expect(
    clippy::struct_field_names,
    reason = "field names are relevant since they are used by the darling derive; so we can't \
              easily change them."
)]
#[darling(attributes(push_strum), supports(enum_any))]
pub struct Enum {
    pub ident: Ident,
    pub vis: Visibility,
    pub generics: Generics,
    pub data: Data<Variant, ()>,

    #[darling(default)]
    pub prefix: String,
    #[darling(default)]
    pub suffix: String,
    #[darling(default)]
    pub enum_iter: Option<EnumIterOpt>,
    #[darling(default)]
    pub display: Option<DisplayOpt>,

    #[darling(default)]
    pub crate_module_path: Option<Path>,
}

#[derive(Debug, Default, FromMeta)]
pub struct EnumIterOpt {
    #[darling(default)]
    pub bounds: Option<Bounds>,
    pub no_automatic_bounds: Flag,
}

#[derive(Debug, Default, FromMeta)]
pub struct DisplayOpt {
    #[darling(default)]
    pub bounds: Option<Bounds>,
    pub no_automatic_bounds: Flag,
}

type WherePredicates = Punctuated<WherePredicate, Token![,]>;

#[derive(Debug, Default, Clone)]
pub struct Bounds(pub WherePredicates);

impl FromMeta for Bounds {
    fn from_meta(item: &Meta) -> Result<Self> {
        match item {
            Meta::List(meta_list) => meta_list
                .parse_args_with(WherePredicates::parse_terminated)
                .map(Bounds)
                .map_err(|e| Error::from(e).with_span(&meta_list.tokens)),
            Meta::NameValue(MetaNameValue {
                value:
                    Expr::Lit(ExprLit {
                        lit: Lit::Str(s), ..
                    }),
                ..
            }) => s
                .parse_with(WherePredicates::parse_terminated)
                .map(Bounds)
                .map_err(|e| Error::from(e).with_span(s)),
            Meta::Path(path) => Err(Error::unsupported_format("word").with_span(path)),
            Meta::NameValue(MetaNameValue { value, .. }) => Err(Error::unexpected_expr_type(value)),
        }
    }
}

impl Enum {
    pub fn variants(&self) -> &[Variant] {
        let Data::Enum(variants) = &self.data else {
            unreachable!("darling only accepts enums here");
        };

        variants
    }
}

/// One enum variant plus its `#[push_strum(...)]` options.
#[derive(Debug, FromVariant)]
#[darling(attributes(push_strum), and_then = Variant::validate)]
pub struct Variant {
    pub ident: Ident,
    pub fields: Fields<VariantField>,
    pub flatten: Flag,
    #[darling(default)]
    pub to_string: Option<FormatArgs>,
    pub disabled: Flag,
}

#[derive(Debug, Clone)]
pub struct FormatArgs {
    pub fmt: FormatString,
    pub args: Vec<FormatArg>,
}

#[derive(Debug, Clone)]
pub enum FormatArg {
    Positional(Expr),
    Named(Ident, Expr),
}

impl FromMeta for FormatArgs {
    fn from_meta(item: &Meta) -> Result<Self> {
        match item {
            Meta::NameValue(MetaNameValue {
                value:
                    Expr::Lit(ExprLit {
                        lit: Lit::Str(fmt), ..
                    }),
                ..
            }) => Ok(Self {
                fmt: fmt.clone().try_into()?,
                args: Vec::new(),
            }),
            Meta::List(list) => list.parse_args::<Self>().map_err(Error::from),
            Meta::Path(path) => Err(darling::Error::unsupported_format("word").with_span(path)),
            Meta::NameValue(MetaNameValue { value, .. }) => Err(Error::unexpected_expr_type(value)),
        }
    }
}

impl Parse for FormatArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let fmt: LitStr = input.parse()?;
        let mut args = Vec::new();
        let mut seen_named = false;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }

            if input.peek(Ident::peek_any) && input.peek2(Token![=]) && !input.peek2(Token![==]) {
                let mut name = Ident::parse_any(input)?;
                if !name.to_string().starts_with("r#")
                    && name != "self"
                    && name != "Self"
                    && name != "super"
                    && name != "crate"
                {
                    name = Ident::new_raw(&name.to_string(), name.span());
                }
                input.parse::<Token![=]>()?;
                let expr: Expr = input.parse()?;
                if args
                    .iter()
                    .any(|n| matches!(n, FormatArg::Named(n, _) if *n == name))
                {
                    return Err(syn::Error::new(
                        name.span(),
                        format!("duplicate argument named `{name}`"),
                    ));
                }
                seen_named = true;
                args.push(FormatArg::Named(name, expr));
            } else {
                let expr: Expr = input.parse()?;
                if seen_named {
                    return Err(syn::Error::new_spanned(
                        expr,
                        "positional arguments cannot follow named arguments",
                    ));
                }
                args.push(FormatArg::Positional(expr));
            }
        }
        Ok(Self {
            fmt: fmt.try_into()?,
            args,
        })
    }
}

impl ToTokens for FormatArg {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        match self {
            Self::Positional(expr) => expr.to_tokens(tokens),
            Self::Named(ident, expr) => quote! { #ident = #expr }.to_tokens(tokens),
        }
    }
}

impl Variant {
    fn validate(self) -> Result<Self> {
        if self.flatten.is_present() && self.fields.len() != 1 {
            return Err(Error::custom(format!(
                "`#[push_strum(flatten)]` requires a variant with exactly one field, but `{}` has \
                 {}",
                self.ident,
                self.fields.len()
            ))
            .with_span(&self.flatten.span()));
        }
        Ok(self)
    }
}

#[derive(Debug, FromField)]
#[darling(attributes(push_strum))]
pub struct VariantField {
    pub ident: Option<Ident>,
    pub ty: Type,
}

impl FormatArgs {
    pub fn as_format_args_code<T>(
        &self,
        fields: impl IntoIterator<Item = (Member, Ident, T)>,
    ) -> syn::Result<(TokenStream, Vec<(T, &Placeholder)>)> {
        let format_str = &self.fmt;
        let (explicit_positional, explicit_named): (Vec<_>, Vec<_>) =
            self.args.iter().partition_map(|arg| match arg {
                FormatArg::Positional(expr) => Either::Left(expr),
                FormatArg::Named(name, expr) => Either::Right((name, expr)),
            });
        let explicit_named_set: HashSet<&Ident> =
            explicit_named.iter().map(|(name, _)| *name).collect();

        let mut required_positional_count: u32 = 0;
        let mut positional_placeholders: HashMap<u32, &Placeholder> = HashMap::new();
        let mut required_named: HashMap<&Ident, Option<&Placeholder>> = HashMap::new();

        for placeholder in &format_str.placeholders {
            match &placeholder.arg {
                Member::Unnamed(index) => {
                    required_positional_count =
                        required_positional_count.max(index.index.saturating_add(1));
                    positional_placeholders
                        .entry(index.index)
                        .or_insert(placeholder);
                }
                Member::Named(name) => {
                    required_named
                        .entry(name)
                        .or_insert(None)
                        .get_or_insert(placeholder);
                }
            }
            for count in [&placeholder.width, &placeholder.precision]
                .into_iter()
                .flatten()
            {
                match count {
                    Count::Argument(Member::Unnamed(index)) => {
                        required_positional_count =
                            required_positional_count.max(index.index.saturating_add(1));
                    }
                    Count::Argument(Member::Named(name)) => {
                        required_named.entry(name).or_insert(None);
                    }
                    Count::Literal(..) => {}
                }
            }
        }

        let required_positional_count =
            usize::try_from(required_positional_count).map_err(|_| {
                syn::Error::new(Span::call_site(), "Failed to convert u32 count to usize")
            })?;

        #[expect(
            clippy::needless_collect,
            reason = "false positive, this is also used to mutably push into"
        )]
        let mut positional_args: Vec<TokenStream> = explicit_positional
            .iter()
            .map(|expr| quote! {#expr})
            .collect();
        let mut named_args: Vec<TokenStream> = explicit_named
            .iter()
            .map(|(name, expr)| quote! { #name = #expr })
            .collect();
        let mut used_fields = Vec::new();

        let mut fields = fields.into_iter().peekable();
        let is_tuple_struct = matches!(fields.peek(), Some((Member::Unnamed(_), _, _)));

        if is_tuple_struct {
            for (position, (_, binding, data)) in fields.enumerate() {
                if position >= required_positional_count {
                    break;
                }
                if position < explicit_positional.len() {
                    continue;
                }
                let placeholder = u32::try_from(position)
                    .ok()
                    .and_then(|p| positional_placeholders.get(&p));
                if let Some(&placeholder) = placeholder {
                    used_fields.push((data, placeholder));
                }
                positional_args.push(binding.to_token_stream());
            }
        } else {
            for (member, binding, data) in fields {
                let Member::Named(name) = member else {
                    continue;
                };
                if explicit_named_set.contains(&name) {
                    continue;
                }
                match required_named.get(&name) {
                    None => continue,
                    Some(Some(placeholder)) => used_fields.push((data, *placeholder)),
                    Some(None) => {}
                }
                named_args.push(quote! { #name = #binding });
            }
        }

        let args = positional_args.into_iter().chain(named_args);
        Ok((
            quote! { ::core::format_args!(#format_str, #(#args),*) },
            used_fields,
        ))
    }
}

#[cfg(test)]
mod test {
    use darling::{FromDeriveInput, FromMeta, FromVariant};
    use proc_macro2::Span;
    use quote::{ToTokens, quote};
    use syn::{Expr, Ident, Member, Meta, parse_quote};
    use test_case::test_case;

    use super::*;

    // -----------------------------------------------------------------------
    // Acceptance tests for the derive input
    // -----------------------------------------------------------------------

    #[test]
    fn enum_with_all_options() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(
                prefix = "pre",
                suffix = "suf",
                enum_iter(bounds = "T: Clone", no_automatic_bounds),
                display(bounds(T: ::core::fmt::Debug)),
                crate_module_path = "::my::krate",
            )]
            pub enum E<T> {
                #[push_strum(to_string("{0} {x}", x = 1))]
                A(T),
                #[push_strum(flatten)]
                B(Inner),
                #[push_strum(disabled)]
                C,
                D { x: u8 },
            }
        })
        .unwrap();

        assert_eq!(input.ident, "E");
        assert_eq!(input.vis, parse_quote!(pub));
        assert_eq!(input.generics, parse_quote!(<T>));
        assert_eq!(input.prefix, "pre");
        assert_eq!(input.suffix, "suf");

        let enum_iter = input.enum_iter.as_ref().unwrap();
        assert_eq!(enum_iter.bounds.as_ref().unwrap().0, parse_quote!(T: Clone));
        assert!(enum_iter.no_automatic_bounds.is_present());

        let display = input.display.as_ref().unwrap();
        assert_eq!(
            display.bounds.as_ref().unwrap().0,
            parse_quote!(T: ::core::fmt::Debug)
        );
        assert!(!display.no_automatic_bounds.is_present());

        assert_eq!(input.crate_module_path, Some(parse_quote!(::my::krate)));

        let [a, b, c, d] = input.variants() else {
            panic!("expected 4 variants, got {:#?}", input.variants());
        };

        assert_eq!(a.ident, "A");
        let to_string = a.to_string.as_ref().unwrap();
        assert_eq!(to_string.fmt.str.value(), "{0} {x}");
        let [FormatArg::Named(name, expr)] = &to_string.args[..] else {
            panic!("expected one named argument, got {:#?}", to_string.args);
        };
        assert_eq!(*name, Ident::new_raw("x", Span::call_site()));
        assert_eq!(*expr, parse_quote!(1));
        assert!(a.fields.is_tuple());
        assert!(a.fields.iter().map(|f| &f.ty).eq([&parse_quote!(T)]));

        assert_eq!(b.ident, "B");
        assert!(b.flatten.is_present());
        assert!(b.fields.iter().map(|f| &f.ty).eq([&parse_quote!(Inner)]));

        assert_eq!(c.ident, "C");
        assert!(c.disabled.is_present());
        assert!(c.fields.is_unit());

        assert_eq!(d.ident, "D");
        assert!(d.to_string.is_none());
        assert!(!d.flatten.is_present());
        assert!(!d.disabled.is_present());
        assert!(d.fields.is_struct());
        assert!(
            d.fields
                .iter()
                .map(|f| (f.ident.as_ref().unwrap(), &f.ty))
                .eq([(&Ident::new("x", Span::call_site()), &parse_quote!(u8))])
        );
    }

    #[test]
    fn enum_without_options() {
        let input = Enum::from_derive_input(&parse_quote! {
            enum E { A }
        })
        .unwrap();

        assert_eq!(input.ident, "E");
        assert_eq!(input.vis, parse_quote!());
        assert_eq!(input.prefix, "");
        assert_eq!(input.suffix, "");
        assert!(input.enum_iter.is_none());
        assert!(input.display.is_none());
        assert!(input.crate_module_path.is_none());

        let [a] = input.variants() else {
            panic!("expected 1 variant, got {:#?}", input.variants());
        };
        assert_eq!(a.ident, "A");
        assert!(a.to_string.is_none());
        assert!(!a.flatten.is_present());
        assert!(!a.disabled.is_present());
    }

    #[test_case(
        &parse_quote!(struct S;),
        "Unsupported shape `struct`. Expected enum with named fields, unnamed fields, or no fields."
        ; "struct"
    )]
    #[test_case(
        &parse_quote!(#[push_strum(nope)] enum E {}),
        "Unknown field: `nope`. Available values: `crate_module_path`, `display`, `enum_iter`, \
         `prefix`, `suffix`"
        ; "unknown_option"
    )]
    #[test_case(
        &parse_quote!(enum E { #[push_strum(to_string = "{")] A }),
        "invalid format string: expected '}' but string was terminated at to_string"
        ; "invalid_format_string"
    )]
    #[test_case(
        &parse_quote!(enum E { #[push_strum(flatten)] A(u8, u8) }),
        "`#[push_strum(flatten)]` requires a variant with exactly one field, but `A` has 2"
        ; "invalid_flatten"
    )]
    fn enum_error(input: &syn::DeriveInput, expected: &str) {
        assert_eq!(
            Enum::from_derive_input(input).unwrap_err().to_string(),
            expected
        );
    }

    // -----------------------------------------------------------------------
    // Bounds::from_meta
    // -----------------------------------------------------------------------

    #[test_case(&parse_quote!(bounds(T: Clone, U: Copy)) ; "list")]
    #[test_case(&parse_quote!(bounds = "T: Clone, U: Copy") ; "string")]
    fn bounds(meta: &Meta) {
        assert_eq!(
            Bounds::from_meta(meta).unwrap().0,
            parse_quote!(T: Clone, U: Copy)
        );
    }

    #[test_case(&parse_quote!(bounds), "Unexpected meta-item format `word`" ; "word")]
    #[test_case(&parse_quote!(bounds = 1), "Unexpected type `lit`" ; "non_string_value")]
    #[test_case(&parse_quote!(bounds = "T:::"), "expected identifier" ; "invalid_string")]
    #[test_case(&parse_quote!(bounds(T:::)), "expected identifier" ; "invalid_list")]
    fn bounds_error(meta: &Meta, expected: &str) {
        assert_eq!(Bounds::from_meta(meta).unwrap_err().to_string(), expected);
    }

    // -----------------------------------------------------------------------
    // FormatArgs::from_meta
    // -----------------------------------------------------------------------

    #[test]
    fn format_args_from_name_value() {
        let args = FormatArgs::from_meta(&parse_quote!(to_string = "{a}")).unwrap();
        assert_eq!(args.fmt.str.value(), "{a}");
        assert!(args.args.is_empty());
    }

    #[test]
    fn format_args_from_list() {
        let args =
            FormatArgs::from_meta(&parse_quote!(to_string("{} {x}", self.0, x = 1))).unwrap();
        assert_eq!(args.fmt.str.value(), "{} {x}");
        let [
            FormatArg::Positional(positional),
            FormatArg::Named(name, named),
        ] = &args.args[..]
        else {
            panic!(
                "expected a positional and a named argument, got {:#?}",
                args.args
            );
        };
        assert_eq!(*positional, parse_quote!(self.0));
        assert_eq!(*name, Ident::new_raw("x", Span::call_site()));
        assert_eq!(*named, parse_quote!(1));
    }

    #[test_case(&parse_quote!(to_string), "Unexpected meta-item format `word`" ; "word")]
    #[test_case(&parse_quote!(to_string = 1), "Unexpected type `lit`" ; "non_string_value")]
    #[test_case(
        &parse_quote!(to_string = "{"),
        "invalid format string: expected '}' but string was terminated"
        ; "invalid_string"
    )]
    #[test_case(
        &parse_quote!(to_string("{")),
        "invalid format string: expected '}' but string was terminated"
        ; "invalid_list"
    )]
    fn format_args_from_meta_error(meta: &Meta, expected: &str) {
        assert_eq!(
            FormatArgs::from_meta(meta).unwrap_err().to_string(),
            expected
        );
    }

    // -----------------------------------------------------------------------
    // FormatArgs::parse
    // -----------------------------------------------------------------------

    #[test_case(quote!("{}") ; "no_args")]
    #[test_case(quote!("{}",) ; "trailing_comma")]
    fn parse_without_args(tokens: TokenStream) {
        let args = syn::parse2::<FormatArgs>(tokens).unwrap();
        assert_eq!(args.fmt.str.value(), "{}");
        assert!(args.args.is_empty());
    }

    #[test]
    fn parse_positional() {
        let args = syn::parse2::<FormatArgs>(quote!("{} {} {}", a, b + 1, c == d,)).unwrap();
        let [
            FormatArg::Positional(a),
            FormatArg::Positional(b),
            FormatArg::Positional(c),
        ] = &args.args[..]
        else {
            panic!("expected 3 positional arguments, got {:#?}", args.args);
        };
        assert_eq!(*a, parse_quote!(a));
        assert_eq!(*b, parse_quote!(b + 1));
        // `==` must not be mistaken for a named argument.
        assert_eq!(*c, parse_quote!(c == d));
    }

    #[test]
    fn parse_named() {
        let args = syn::parse2::<FormatArgs>(quote!("{x} {type}", 1, x = a, r#type = b)).unwrap();
        let [
            FormatArg::Positional(positional),
            FormatArg::Named(x, a),
            FormatArg::Named(ty, b),
        ] = &args.args[..]
        else {
            panic!(
                "expected 1 positional and 2 named arguments, got {:#?}",
                args.args
            );
        };
        assert_eq!(*positional, parse_quote!(1));
        // Names are made raw so they match the placeholders of the format
        // string.
        assert_eq!(*x, Ident::new_raw("x", Span::call_site()));
        assert_eq!(*a, parse_quote!(a));
        assert_eq!(*ty, Ident::new_raw("type", Span::call_site()));
        assert_eq!(*b, parse_quote!(b));
    }

    #[test_case(quote!(1), "expected string literal" ; "not_a_string")]
    #[test_case(quote!("{}" 1), "expected `,`" ; "missing_comma")]
    #[test_case(
        quote!("{"),
        "invalid format string: expected '}' but string was terminated"
        ; "invalid_format_string"
    )]
    #[test_case(quote!("{x}", x = 1, x = 2), "duplicate argument named `r#x`" ; "duplicate_named")]
    #[test_case(
        quote!("{x}", x = 1, r#x = 2),
        "duplicate argument named `r#x`"
        ; "duplicate_named_raw"
    )]
    #[test_case(
        quote!("{} {x}", x = 1, 2),
        "positional arguments cannot follow named arguments"
        ; "positional_after_named"
    )]
    fn parse_error(tokens: TokenStream, expected: &str) {
        assert_eq!(
            syn::parse2::<FormatArgs>(tokens).unwrap_err().to_string(),
            expected
        );
    }

    // -----------------------------------------------------------------------
    // FormatArg::to_tokens
    // -----------------------------------------------------------------------

    #[test]
    fn format_arg_positional_to_tokens() {
        let arg = FormatArg::Positional(parse_quote!(a + 1));
        assert_eq!(
            syn::parse2::<Expr>(arg.to_token_stream()).unwrap(),
            parse_quote!(a + 1)
        );
    }

    #[test]
    fn format_arg_named_to_tokens() {
        let arg = FormatArg::Named(Ident::new_raw("x", Span::call_site()), parse_quote!(a + 1));
        assert_eq!(
            syn::parse2::<Expr>(arg.to_token_stream()).unwrap(),
            parse_quote!(r#x = a + 1)
        );
    }

    // -----------------------------------------------------------------------
    // Variant::validate
    // -----------------------------------------------------------------------

    #[test_case(&parse_quote!(#[push_strum(flatten)] A(u8)) ; "flatten_tuple")]
    #[test_case(&parse_quote!(#[push_strum(flatten)] A { inner: u8 }) ; "flatten_struct")]
    #[test_case(&parse_quote!(A) ; "unit")]
    #[test_case(&parse_quote!(A(u8, u8)) ; "tuple")]
    fn variant_valid(variant: &syn::Variant) {
        assert_eq!(Variant::from_variant(variant).unwrap().ident, "A");
    }

    #[test_case(&parse_quote!(#[push_strum(flatten)] A), 0 ; "unit")]
    #[test_case(&parse_quote!(#[push_strum(flatten)] A(u8, u8)), 2 ; "tuple")]
    #[test_case(&parse_quote!(#[push_strum(flatten)] A { a: u8, b: u8 }), 2 ; "struct")]
    fn variant_flatten_wrong_field_count(variant: &syn::Variant, count: usize) {
        assert_eq!(
            Variant::from_variant(variant).unwrap_err().to_string(),
            format!(
                "`#[push_strum(flatten)]` requires a variant with exactly one field, but `A` has \
                 {count}"
            )
        );
    }

    // -----------------------------------------------------------------------
    // FormatArgs::as_format_args_code
    // -----------------------------------------------------------------------
    //
    // Named fields are passed with raw idents, matching what the format string
    // parser and `FormatArgs::parse` produce.

    #[test]
    fn code_tuple_fields() {
        let args = syn::parse2::<FormatArgs>(quote!("{0} {1:2$}")).unwrap();
        let fields: [(Member, Ident, &str); 4] = [
            (parse_quote!(0), parse_quote!(f0), "a"),
            (parse_quote!(1), parse_quote!(f1), "b"),
            (parse_quote!(2), parse_quote!(f2), "c"),
            (parse_quote!(3), parse_quote!(f3), "d"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        // `f2` is only used as a width, `f3` not at all.
        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{0} {1:2$}", f0, f1, f2))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("a", &Member::from(0)), ("b", &Member::from(1))])
        );
    }

    #[test]
    fn code_tuple_fields_precision_star() {
        let args = syn::parse2::<FormatArgs>(quote!("{:.*}")).unwrap();
        let fields: [(Member, Ident, &str); 2] = [
            (parse_quote!(0), parse_quote!(f0), "a"),
            (parse_quote!(1), parse_quote!(f1), "b"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{:.*}", f0, f1))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("b", &Member::from(1))])
        );
    }

    #[test]
    fn code_tuple_fields_with_explicit_positional() {
        let args = syn::parse2::<FormatArgs>(quote!("{} {}", 10)).unwrap();
        let fields: [(Member, Ident, &str); 2] = [
            (parse_quote!(0), parse_quote!(f0), "a"),
            (parse_quote!(1), parse_quote!(f1), "b"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        // The explicit argument replaces the first field.
        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{} {}", 10, f1))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("b", &Member::from(1))])
        );
    }

    #[test]
    fn code_named_fields() {
        let args = syn::parse2::<FormatArgs>(quote!("{a} {type}")).unwrap();
        let fields: [(Member, Ident, &str); 3] = [
            (parse_quote!(r#a), parse_quote!(fa), "a"),
            (parse_quote!(r#type), parse_quote!(ft), "type"),
            (parse_quote!(r#unused), parse_quote!(fu), "unused"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{a} {type}", r#a = fa, r#type = ft))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("a", &parse_quote!(r#a)), ("type", &parse_quote!(r#type)),])
        );
    }

    #[test]
    fn code_named_fields_with_explicit_named() {
        let args = syn::parse2::<FormatArgs>(quote!("{a} {b}", a = 1)).unwrap();
        let fields: [(Member, Ident, &str); 2] = [
            (parse_quote!(r#a), parse_quote!(fa), "a"),
            (parse_quote!(r#b), parse_quote!(fb), "b"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        // The explicit argument replaces the field `a`.
        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{a} {b}", r#a = 1, r#b = fb))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("b", &parse_quote!(r#b))])
        );
    }

    #[test]
    fn code_named_field_used_as_count_only() {
        let args = syn::parse2::<FormatArgs>(quote!("{b:a$}")).unwrap();
        let fields: [(Member, Ident, &str); 2] = [
            (parse_quote!(r#a), parse_quote!(fa), "a"),
            (parse_quote!(r#b), parse_quote!(fb), "b"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        // `a` is passed, but it is not formatted itself.
        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{b:a$}", r#a = fa, r#b = fb))
        );
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("b", &parse_quote!(r#b))])
        );
    }

    #[test]
    fn code_named_field_used_as_placeholder_and_count() {
        let args = syn::parse2::<FormatArgs>(quote!("{a} {b:a$}")).unwrap();
        let fields: [(Member, Ident, &str); 2] = [
            (parse_quote!(r#a), parse_quote!(fa), "a"),
            (parse_quote!(r#b), parse_quote!(fb), "b"),
        ];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{a} {b:a$}", r#a = fa, r#b = fb))
        );
        // `a` is formatted by `{a}`, even though `{b:a$}` also uses it as a
        // width.
        assert!(
            used.into_iter()
                .map(|(data, placeholder)| (data, &placeholder.arg))
                .eq([("a", &parse_quote!(r#a)), ("b", &parse_quote!(r#b))])
        );
    }

    #[test]
    fn code_named_count_on_positional_placeholder() {
        let args = syn::parse2::<FormatArgs>(quote!("{0:w$}", x)).unwrap();
        let fields: [(Member, Ident, &str); 1] = [(parse_quote!(r#w), parse_quote!(fw), "w")];
        let (tokens, used) = args.as_format_args_code(fields).unwrap();

        // The field `w` is needed as the width of `{0}`.
        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("{0:w$}", x, r#w = fw))
        );
        assert!(used.is_empty());
    }

    #[test]
    fn code_unit_variant() {
        let args = syn::parse2::<FormatArgs>(quote!("plain")).unwrap();
        let (tokens, used) = args.as_format_args_code::<&str>([]).unwrap();

        assert_eq!(
            syn::parse2::<Expr>(tokens).unwrap(),
            parse_quote!(::core::format_args!("plain",))
        );
        assert!(used.is_empty());
    }
}
