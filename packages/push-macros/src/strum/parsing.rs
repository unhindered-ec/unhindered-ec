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
    Expr, ExprLit, Generics, Ident, Lit, LitStr, Member, Meta, MetaNameValue, Path, Token,
    Visibility, WherePredicate,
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

            if input.peek(Ident) && input.peek2(Token![=]) && !input.peek2(Token![==]) {
                let mut name: Ident = input.parse()?;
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
    pub ty: syn::Type,
}

impl super::parsing::FormatArgs {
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
            let counts = [&placeholder.width, &placeholder.precision];
            match &placeholder.arg {
                Member::Unnamed(index) => {
                    let mut max_index = index.index;
                    for count in counts.into_iter().flatten() {
                        if let Count::Argument(Member::Unnamed(i)) = count {
                            max_index = max_index.max(i.index);
                        }
                    }
                    required_positional_count =
                        required_positional_count.max(max_index.saturating_add(1));
                    positional_placeholders
                        .entry(index.index)
                        .or_insert(placeholder);
                }
                Member::Named(name) => {
                    required_named.insert(name, Some(placeholder));
                    for count in counts.into_iter().flatten() {
                        if let Count::Argument(Member::Named(i)) = count {
                            required_named.insert(i, None);
                        }
                    }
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
            quote! {
                ::core::format_args!(#format_str, #(#args),*)
            },
            used_fields,
        ))
    }
}
