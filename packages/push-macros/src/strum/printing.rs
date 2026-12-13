use darling::ast::Style;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{
    Ident, Index, Member, Token, TraitBoundModifiers, TypeParamBound, WhereClause, WherePredicate,
    ext::IdentExt, punctuated::Punctuated,
};

#[expect(
    clippy::too_many_lines,
    reason = "printing code, kind of hard to cut down in size"
)]
pub fn derive_display(input: &super::parsing::Enum) -> manyhow::Result<proc_macro2::TokenStream> {
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let mut where_clause = where_clause.cloned().unwrap_or_else(|| WhereClause {
        where_token: syn::Token![where](Span::mixed_site()),
        predicates: Punctuated::default(),
    });

    if let Some(display_opts) = input.display.as_ref()
        && let Some(bounds) = display_opts.bounds.as_ref()
    {
        where_clause.predicates.extend(bounds.0.iter().cloned());
    }

    let mut add_predicate: Box<dyn FnMut(WherePredicate)> = if input
        .display
        .as_ref()
        .is_some_and(|v| v.no_automatic_bounds.is_present())
    {
        Box::new(|_: WherePredicate| {})
    } else {
        Box::new(|predicate: WherePredicate| {
            where_clause.predicates.push(predicate);
        })
    };

    let ident = &input.ident;
    let formatter = Ident::new("f", Span::mixed_site());

    let arms = input
        .variants()
        .iter()
        .map(|v| -> manyhow::Result<TokenStream> {
            let variant = &v.ident;

            let bindings = v
                .fields
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let t = &f.ty;
                    let (f, b) = f.ident.as_ref().map_or_else(
                        || {
                            (
                                Member::Unnamed(Index {
                                    index: u32::try_from(i).unwrap_or(u32::MAX),
                                    span: Span::mixed_site(),
                                }),
                                Ident::new_raw(&format!("_{i}"), Span::mixed_site()),
                            )
                        },
                        |i| (Member::Named(i.clone()), i.clone()),
                    );
                    (f, b, t)
                })
                .collect::<Vec<_>>();

            let to_string = if let Some(to_str) = &v.to_string {
                let (str, used_fields) =
                    to_str.as_format_args_code(bindings.iter().map(|(member, binding, ty)| {
                        (
                            match member {
                                Member::Named(name) => Member::Named(Ident::new_raw(
                                    &name.unraw().to_string(),
                                    name.span(),
                                )),
                                Member::Unnamed(index) => Member::Unnamed(index.clone()),
                            },
                            binding.clone(),
                            *ty,
                        )
                    }))?;

                for (field, binding) in used_fields {
                    add_predicate(WherePredicate::Type(syn::PredicateType {
                        attrs: Vec::new(),
                        lifetimes: None,
                        bounded_ty: field.clone(),
                        colon_token: Token![:](Span::mixed_site()),
                        bounds: Punctuated::from_iter([TypeParamBound::Trait(syn::TraitBound {
                            paren_token: None,
                            lifetimes: None,
                            modifiers: TraitBoundModifiers::default(),
                            maybe: None,
                            path: binding.format_trait.path(),
                        })]),
                    }));
                }
                quote::quote! { write!(#formatter, "{}", #str) }
            } else {
                let prefix = &input.prefix;
                let suffix = &input.suffix;
                let lit = format!("{prefix}{}{suffix}", variant.unraw());
                quote::quote! { #formatter.write_str(#lit) }
            };
            let fields = bindings.iter().map(|(f, b, _)| quote::quote! {#f: #b});
            Ok(quote::quote! {
                #ident::#variant { #(#fields),* } => #to_string,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    drop(add_predicate);
    let where_clause = (!where_clause.predicates.is_empty()).then_some(where_clause);
    let scrutinee = if arms.is_empty() {
        quote! {*self}
    } else {
        quote! {self}
    };

    Ok(quote::quote! {
        #[automatically_derived]
        impl #impl_generics ::core::fmt::Display for #ident #ty_generics #where_clause {
            fn fmt(&self, #formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match #scrutinee {
                    #(#arms)*
                }
            }
        }
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "formatting code, kind of hard to cut down in size"
)]
pub fn derive_enum_iter(input: &super::parsing::Enum) -> manyhow::Result<proc_macro2::TokenStream> {
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let mut where_clause = where_clause.cloned().unwrap_or_else(|| WhereClause {
        where_token: syn::Token![where](Span::mixed_site()),
        predicates: Punctuated::default(),
    });

    if let Some(enum_iter_opts) = input.enum_iter.as_ref()
        && let Some(bounds) = enum_iter_opts.bounds.as_ref()
    {
        where_clause.predicates.extend(bounds.0.iter().cloned());
    }

    let mut add_predicate: Box<dyn FnMut(WherePredicate)> = if input
        .enum_iter
        .as_ref()
        .is_some_and(|v| v.no_automatic_bounds.is_present())
    {
        Box::new(|_: WherePredicate| {})
    } else {
        Box::new(|predicate: WherePredicate| {
            where_clause.predicates.push(predicate);
        })
    };

    let ident = &input.ident;
    let strum_module_path = input
        .crate_module_path
        .clone()
        .unwrap_or_else(|| syn::parse_quote!(::strum));

    let iter_name_str = format!("{}Iter", ident.unraw());
    let iter_name = syn::Ident::new_raw(&iter_name_str, Span::call_site());

    let iter_enum_name_str = format!("{}IterEnum", ident.unraw());
    let iter_enum_name = syn::Ident::new_raw(&iter_enum_name_str, Span::mixed_site());

    let mut slot = 0usize;

    let mut enum_arms = Vec::new();
    let mut front_arms = Vec::new();
    let mut back_arms = Vec::new();
    let mut front_descent_arms = Vec::new();
    let mut back_descent_arms = Vec::new();
    let mut clone_arms = Vec::new();
    let mut size_terms = Vec::new();

    for v in input.variants() {
        if v.disabled.is_present() {
            continue;
        }

        let var_ident = &v.ident;

        if v.flatten.is_present() {
            if v.fields.len() > 1 {
                return Err(syn::Error::new(
                    v.ident.span(),
                    "Cannot flatten enum variants with more than one field.",
                )
                .into());
            }

            let field = v.fields.iter().next().ok_or_else(|| {
                syn::Error::new(v.ident.span(), "Cannot flatten unit enum variants.")
            })?;

            let arm_ident = syn::Ident::new(&format!("Field{slot}"), Span::mixed_site());
            let ty = &field.ty;

            add_predicate(syn::parse_quote!(#ty: #strum_module_path::IntoEnumIterator));
            add_predicate(syn::parse_quote!(
                <#ty as #strum_module_path::IntoEnumIterator>::Iterator:
                    ::core::iter::DoubleEndedIterator
                    + ::core::iter::ExactSizeIterator
                    + ::core::clone::Clone
            ));

            let wrap = if v.fields.style == Style::Struct {
                let field_ident = &field.ident;
                quote! { #ident::#var_ident { #field_ident: v } }
            } else {
                quote! { #ident::#var_ident(v) }
            };
            let new_iter = quote! {
                #iter_enum_name::#arm_ident(<#ty as #strum_module_path::IntoEnumIterator>::iter())
            };

            enum_arms.push(quote! {
                #arm_ident(<#ty as #strum_module_path::IntoEnumIterator>::Iterator),
            });

            front_arms.push(quote! {
                #slot => {
                    self.front_descent = if ::core::matches!(
                        self.back_descent,
                        ::core::option::Option::Some(#iter_enum_name::#arm_ident(_))
                    ) {
                        self.back_descent.take()
                    } else {
                        ::core::option::Option::Some(#new_iter)
                    };
                }
            });
            back_arms.push(quote! {
                #slot => {
                    self.back_descent = if ::core::matches!(
                        self.front_descent,
                        ::core::option::Option::Some(#iter_enum_name::#arm_ident(_))
                    ) {
                        self.front_descent.take()
                    } else {
                        ::core::option::Option::Some(#new_iter)
                    };
                }
            });

            front_descent_arms.push(quote! {
                #iter_enum_name::#arm_ident(it) => it.next().map(|v| #wrap),
            });
            back_descent_arms.push(quote! {
                #iter_enum_name::#arm_ident(it) => it.next_back().map(|v| #wrap),
            });
            clone_arms.push(quote! {
                #iter_enum_name::#arm_ident(it) => #iter_enum_name::#arm_ident(it.clone()),
            });

            size_terms.push(quote! {
                if self.idx <= #slot && #slot + self.back_idx < SLOTS {
                    let inner = match (&self.front_descent, &self.back_descent) {
                        (::core::option::Option::Some(#iter_enum_name::#arm_ident(it)), _)
                        | (_, ::core::option::Option::Some(#iter_enum_name::#arm_ident(it))) => {
                            ::core::iter::ExactSizeIterator::len(it)
                        }
                        _ => ::core::iter::ExactSizeIterator::len(
                            &<#ty as #strum_module_path::IntoEnumIterator>::iter(),
                        ),
                    };
                    len = len - 1 + inner;
                }
            });

            slot = slot.saturating_add(1);
            continue;
        }

        let params = match v.fields.style {
            Style::Tuple => {
                let defaults = v.fields.iter().map(|v| {
                    let ty = &v.ty;
                    add_predicate(syn::parse_quote!(#ty: ::core::default::Default));
                    quote! {::core::default::Default::default()}
                });
                quote! {(#(#defaults),*)}
            }
            Style::Struct => {
                let defaults = v.fields.iter().map(|v| {
                    let ty = &v.ty;
                    add_predicate(syn::parse_quote!(#ty: ::core::default::Default));
                    let ident = &v.ident;
                    quote! { #ident: ::core::default::Default::default()}
                });
                quote! {{#(#defaults),*}}
            }
            Style::Unit => quote! {},
        };

        front_arms.push(quote! {
            #slot => {
                self.idx += 1;
                return ::core::option::Option::Some(#ident::#var_ident #params);
            }
        });
        back_arms.push(quote! {
            #slot => {
                self.back_idx += 1;
                return ::core::option::Option::Some(#ident::#var_ident #params);
            }
        });

        slot = slot.saturating_add(1);
    }
    let slot_count = slot;

    let doc_comment = format!("An iterator over the variants of [{ident}]");
    let vis = &input.vis;

    drop(add_predicate);
    let where_clause = (!where_clause.predicates.is_empty()).then_some(where_clause);

    Ok(quote::quote! {
        #[allow(non_camel_case_types)]
        enum #iter_enum_name #impl_generics #where_clause {
            #(#enum_arms)*
            Phantom(::core::marker::PhantomData<fn() -> #ident #ty_generics>),
        }

        #[automatically_derived]
        impl #impl_generics ::core::clone::Clone for #iter_enum_name #ty_generics #where_clause {
            #[inline]
            fn clone(&self) -> Self {
                match self {
                    #(#clone_arms)*
                    #iter_enum_name::Phantom(p) => #iter_enum_name::Phantom(*p),
                }
            }
        }

        #[doc = #doc_comment]
        #[allow(missing_copy_implementations)]
        #vis struct #iter_name #impl_generics #where_clause {
            idx: usize,
            front_descent: ::core::option::Option<#iter_enum_name #ty_generics>,
            back_idx: usize,
            back_descent: ::core::option::Option<#iter_enum_name #ty_generics>,
        }

        #[automatically_derived]
        impl #impl_generics ::core::fmt::Debug for #iter_name #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#iter_name_str)
                    .field("len", &::core::iter::ExactSizeIterator::len(self))
                    .finish()
            }
        }

        #[automatically_derived]
        impl #impl_generics
            #strum_module_path::IntoEnumIterator
        for
            #ident #ty_generics #where_clause
        {
            type Iterator = #iter_name #ty_generics;

            #[inline]
            fn iter() -> #iter_name #ty_generics {
                #iter_name {
                    idx: 0,
                    front_descent: ::core::option::Option::None,
                    back_idx: 0,
                    back_descent: ::core::option::Option::None,
                }
            }
        }

        #[automatically_derived]
        impl #impl_generics ::core::iter::Iterator for #iter_name #ty_generics #where_clause {
            type Item = #ident #ty_generics;

            fn next(&mut self) -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item> {
                const SLOTS: usize = #slot_count;
                loop {
                    if self.idx + self.back_idx >= SLOTS {
                        return ::core::option::Option::None;
                    }

                    if let ::core::option::Option::Some(descent) = &mut self.front_descent {
                        let item = match descent {
                            #(#front_descent_arms)*
                            #iter_enum_name::Phantom(_) => ::core::option::Option::None,
                        };
                        if item.is_some() {
                            return item;
                        }
                        self.front_descent = ::core::option::Option::None;
                        self.idx += 1;
                        continue;
                    }

                    match self.idx {
                        #(#front_arms)*
                        _ => return ::core::option::Option::None,
                    }
                }
            }

            #[inline]
            fn size_hint(&self) -> (usize, ::core::option::Option<usize>) {
                const SLOTS: usize = #slot_count;
                let mut len = SLOTS.saturating_sub(self.idx + self.back_idx);
                #(#size_terms)*
                (len, ::core::option::Option::Some(len))
            }
        }

        #[automatically_derived]
        impl #impl_generics
            ::core::iter::ExactSizeIterator
        for
            #iter_name #ty_generics #where_clause
        {
            #[inline]
            fn len(&self) -> usize {
                self.size_hint().0
            }
        }

        #[automatically_derived]
        impl #impl_generics
            ::core::iter::DoubleEndedIterator
        for
            #iter_name #ty_generics #where_clause
        {
            fn next_back(&mut self)
                -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item>
            {
                const SLOTS: usize = #slot_count;
                loop {
                    if self.idx + self.back_idx >= SLOTS {
                        return ::core::option::Option::None;
                    }

                    if let ::core::option::Option::Some(descent) = &mut self.back_descent {
                        let item = match descent {
                            #(#back_descent_arms)*
                            #iter_enum_name::Phantom(_) => ::core::option::Option::None,
                        };
                        if item.is_some() {
                            return item;
                        }
                        self.back_descent = ::core::option::Option::None;
                        self.back_idx += 1;
                        continue;
                    }

                    match SLOTS - 1 - self.back_idx {
                        #(#back_arms)*
                        _ => return ::core::option::Option::None,
                    }
                }
            }
        }

        #[automatically_derived]
        impl #impl_generics
            ::core::iter::FusedIterator
        for #iter_name #ty_generics #where_clause { }

        #[automatically_derived]
        impl #impl_generics ::core::clone::Clone for #iter_name #ty_generics #where_clause {
            #[inline]
            fn clone(&self) -> #iter_name #ty_generics {
                #iter_name {
                    idx: self.idx,
                    front_descent: self.front_descent.clone(),
                    back_idx: self.back_idx,
                    back_descent: self.back_descent.clone(),
                }
            }
        }
    })
}

#[cfg(test)]
mod test {
    use darling::FromDeriveInput;
    use syn::{Ident, Item, parse_quote};

    use super::{super::parsing::Enum, *};

    // -----------------------------------------------------------------------
    // derive_display
    // -----------------------------------------------------------------------

    #[test]
    #[rustfmt::skip]
    fn display_default_uses_prefix_variant_suffix() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(prefix = "<", suffix = ">")]
            enum E { A, B(u8), C { x: u8 } }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl ::core::fmt::Display for E {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::A {} => f.write_str("<A>"),
                            E::B { 0: r#_0 } => f.write_str("<B>"),
                            E::C { x: x } => f.write_str("<C>"),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_default_unraws_variant_name() {
        let input = Enum::from_derive_input(&parse_quote! {
            enum E { r#match }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl ::core::fmt::Display for E {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::r#match {} => f.write_str("match"),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_tuple_fields_get_format_trait_bounds() {
        // `{0}` is bound by its first placeholder (`x`), `2` is only a width.
        let input = Enum::from_derive_input(&parse_quote! {
            enum E<T, U> {
                #[push_strum(to_string = "{0:x} {1:?} {0:2$}")]
                B(T, U, usize),
            }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl<T, U> ::core::fmt::Display for E<T, U>
                where
                    T: ::core::fmt::LowerHex,
                    U: ::core::fmt::Debug
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::B { 0: r#_0, 1: r#_1, 2: r#_2 } => write!(
                                f,
                                "{}",
                                ::core::format_args!("{0:x} {1:?} {0:2$}", r#_0, r#_1, r#_2)
                            ),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_explicit_args_replace_fields() {
        // The explicit `1` replaces field 0, so `T` needs no bound.
        let input = Enum::from_derive_input(&parse_quote! {
            enum E<T, U> {
                #[push_strum(to_string("{} {}", 1))]
                B(T, U),
            }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl<T, U> ::core::fmt::Display for E<T, U>
                where
                    U: ::core::fmt::Display
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::B { 0: r#_0, 1: r#_1 } => write!(f, "{}", ::core::format_args!("{} {}", 1, r#_1)),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_struct_fields_get_format_trait_bounds() {
        let input = Enum::from_derive_input(&parse_quote! {
            enum E<T> {
                #[push_strum(to_string = "{x:?}")]
                C { x: T, y: u8 },
            }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl<T> ::core::fmt::Display for E<T>
                where
                    T: ::core::fmt::Debug
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::C { x: x, y: y } => write!(f, "{}", ::core::format_args!("{x:?}", r#x = x)),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_user_bounds_come_after_existing_where_clause() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(display(bounds = "T: Clone"))]
            enum E<T> where T: Copy {
                #[push_strum(to_string = "{0}")]
                A(T),
            }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl<T> ::core::fmt::Display for E<T>
                where
                    T: Copy,
                    T: Clone,
                    T: ::core::fmt::Display
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::A { 0: r#_0 } => write!(f, "{}", ::core::format_args!("{0}", r#_0)),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    fn display_no_automatic_bounds() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(display(bounds(T: Clone), no_automatic_bounds))]
            enum E<T> where T: Copy {
                #[push_strum(to_string = "{0}")]
                A(T),
            }
        })
        .unwrap();

        assert_eq!(
            syn::parse2::<syn::ItemImpl>(derive_display(&input).unwrap()).unwrap(),
            parse_quote! {
                #[automatically_derived]
                impl<T> ::core::fmt::Display for E<T>
                where
                    T: Copy,
                    T: Clone
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        match self {
                            E::A { 0: r#_0 } => write!(f, "{}", ::core::format_args!("{0}", r#_0)),
                        }
                    }
                }
            }
        );
    }

    // -----------------------------------------------------------------------
    // derive_enum_iter
    // -----------------------------------------------------------------------
    //
    // Generated items, in order: 0 iter enum, 1 its `Clone`, 2 iter struct,
    // 3 `Debug`, 4 `IntoEnumIterator`, 5 `Iterator`, 6 `ExactSizeIterator`,
    // 7 `DoubleEndedIterator`, 8 `FusedIterator`, 9 `Clone`.

    #[test]
    #[rustfmt::skip]
    #[expect(clippy::too_many_lines, reason = "Expected macro output")]
    fn enum_iter_full_output() {
        // Unit, tuple and struct variants, a flattened variant and a disabled one.
        let input = Enum::from_derive_input(&parse_quote! {
            pub enum E<T> {
                A,
                B(T),
                C { x: u8 },
                #[push_strum(flatten)]
                D(Inner),
                #[push_strum(disabled)]
                X,
            }
        })
        .unwrap();

        // Round-trip through prettyplease so trailing commas and block-wrapped
        // match arms don't matter; the comparison itself is on syn's AST.
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();
        let file = syn::parse_str::<syn::File>(&prettyplease::unparse(&file)).unwrap();

        assert_eq!(
            file,
            parse_quote! {
                #[allow(non_camel_case_types)]
                enum r#EIterEnum<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    Field3(<Inner as ::strum::IntoEnumIterator>::Iterator),
                    Phantom(::core::marker::PhantomData<fn() -> E<T>>),
                }
                #[automatically_derived]
                impl<T> ::core::clone::Clone for r#EIterEnum<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    #[inline]
                    fn clone(&self) -> Self {
                        match self {
                            r#EIterEnum::Field3(it) => r#EIterEnum::Field3(it.clone()),
                            r#EIterEnum::Phantom(p) => r#EIterEnum::Phantom(*p),
                        }
                    }
                }
                #[doc = "An iterator over the variants of [E]"]
                #[allow(missing_copy_implementations)]
                pub struct r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    idx: usize,
                    front_descent: ::core::option::Option<r#EIterEnum<T>>,
                    back_idx: usize,
                    back_descent: ::core::option::Option<r#EIterEnum<T>>,
                }
                #[automatically_derived]
                impl<T> ::core::fmt::Debug for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                        f.debug_struct("EIter")
                            .field("len", &::core::iter::ExactSizeIterator::len(self))
                            .finish()
                    }
                }
                #[automatically_derived]
                impl<T> ::strum::IntoEnumIterator for E<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    type Iterator = r#EIter<T>;
                    #[inline]
                    fn iter() -> r#EIter<T> {
                        r#EIter {
                            idx: 0,
                            front_descent: ::core::option::Option::None,
                            back_idx: 0,
                            back_descent: ::core::option::Option::None,
                        }
                    }
                }
                #[automatically_derived]
                impl<T> ::core::iter::Iterator for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    type Item = E<T>;
                    fn next(
                        &mut self,
                    ) -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item> {
                        const SLOTS: usize = 4usize;
                        loop {
                            if self.idx + self.back_idx >= SLOTS {
                                return ::core::option::Option::None;
                            }
                            if let ::core::option::Option::Some(descent) = &mut self.front_descent {
                                let item = match descent {
                                    r#EIterEnum::Field3(it) => it.next().map(|v| E::D(v)),
                                    r#EIterEnum::Phantom(_) => ::core::option::Option::None,
                                };
                                if item.is_some() {
                                    return item;
                                }
                                self.front_descent = ::core::option::Option::None;
                                self.idx += 1;
                                continue;
                            }
                            match self.idx {
                                0usize => {
                                    self.idx += 1;
                                    return ::core::option::Option::Some(E::A);
                                }
                                1usize => {
                                    self.idx += 1;
                                    return ::core::option::Option::Some(
                                        E::B(::core::default::Default::default()),
                                    );
                                }
                                2usize => {
                                    self.idx += 1;
                                    return ::core::option::Option::Some(E::C {
                                        x: ::core::default::Default::default(),
                                    });
                                }
                                3usize => {
                                    self.front_descent = if ::core::matches!(
                                        self.back_descent,
                                        ::core::option::Option::Some(r#EIterEnum::Field3(_))
                                    ) {
                                        self.back_descent.take()
                                    } else {
                                        ::core::option::Option::Some(
                                            r#EIterEnum::Field3(
                                                <Inner as ::strum::IntoEnumIterator>::iter(),
                                            ),
                                        )
                                    };
                                }
                                _ => return ::core::option::Option::None,
                            }
                        }
                    }
                    #[inline]
                    fn size_hint(&self) -> (usize, ::core::option::Option<usize>) {
                        const SLOTS: usize = 4usize;
                        let mut len = SLOTS.saturating_sub(self.idx + self.back_idx);
                        if self.idx <= 3usize && 3usize + self.back_idx < SLOTS {
                            let inner = match (&self.front_descent, &self.back_descent) {
                                (::core::option::Option::Some(r#EIterEnum::Field3(it)), _)
                                | (_, ::core::option::Option::Some(r#EIterEnum::Field3(it))) => {
                                    ::core::iter::ExactSizeIterator::len(it)
                                }
                                _ => {
                                    ::core::iter::ExactSizeIterator::len(
                                        &<Inner as ::strum::IntoEnumIterator>::iter(),
                                    )
                                }
                            };
                            len = len - 1 + inner;
                        }
                        (len, ::core::option::Option::Some(len))
                    }
                }
                #[automatically_derived]
                impl<T> ::core::iter::ExactSizeIterator for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    #[inline]
                    fn len(&self) -> usize {
                        self.size_hint().0
                    }
                }
                #[automatically_derived]
                impl<T> ::core::iter::DoubleEndedIterator for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    fn next_back(
                        &mut self,
                    ) -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item> {
                        const SLOTS: usize = 4usize;
                        loop {
                            if self.idx + self.back_idx >= SLOTS {
                                return ::core::option::Option::None;
                            }
                            if let ::core::option::Option::Some(descent) = &mut self.back_descent {
                                let item = match descent {
                                    r#EIterEnum::Field3(it) => it.next_back().map(|v| E::D(v)),
                                    r#EIterEnum::Phantom(_) => ::core::option::Option::None,
                                };
                                if item.is_some() {
                                    return item;
                                }
                                self.back_descent = ::core::option::Option::None;
                                self.back_idx += 1;
                                continue;
                            }
                            match SLOTS - 1 - self.back_idx {
                                0usize => {
                                    self.back_idx += 1;
                                    return ::core::option::Option::Some(E::A);
                                }
                                1usize => {
                                    self.back_idx += 1;
                                    return ::core::option::Option::Some(
                                        E::B(::core::default::Default::default()),
                                    );
                                }
                                2usize => {
                                    self.back_idx += 1;
                                    return ::core::option::Option::Some(E::C {
                                        x: ::core::default::Default::default(),
                                    });
                                }
                                3usize => {
                                    self.back_descent = if ::core::matches!(
                                        self.front_descent,
                                        ::core::option::Option::Some(r#EIterEnum::Field3(_))
                                    ) {
                                        self.front_descent.take()
                                    } else {
                                        ::core::option::Option::Some(
                                            r#EIterEnum::Field3(
                                                <Inner as ::strum::IntoEnumIterator>::iter(),
                                            ),
                                        )
                                    };
                                }
                                _ => return ::core::option::Option::None,
                            }
                        }
                    }
                }
                #[automatically_derived]
                impl<T> ::core::iter::FusedIterator for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {}
                #[automatically_derived]
                impl<T> ::core::clone::Clone for r#EIter<T>
                where
                    T: ::core::default::Default,
                    u8: ::core::default::Default,
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    #[inline]
                    fn clone(&self) -> r#EIter<T> {
                        r#EIter {
                            idx: self.idx,
                            front_descent: self.front_descent.clone(),
                            back_idx: self.back_idx,
                            back_descent: self.back_descent.clone(),
                        }
                    }
                }
            }
        );
    }

    #[test]
    #[rustfmt::skip]
    #[expect(clippy::too_many_lines, reason = "Expected macro output")]
    fn enum_iter_flatten_struct_variant() {
        let input = Enum::from_derive_input(&parse_quote! {
            enum E {
                #[push_strum(flatten)]
                F { inner: Inner },
            }
        })
        .unwrap();
        // Round-trip through prettyplease so trailing commas and block-wrapped
        // match arms don't matter; the comparison itself is on syn's AST.
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();
        let file = syn::parse_str::<syn::File>(&prettyplease::unparse(&file)).unwrap();

        assert_eq!(
            file.items[5],
            parse_quote! {
                #[automatically_derived]
                impl ::core::iter::Iterator for r#EIter
                where
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    type Item = E;
                    fn next(
                        &mut self,
                    ) -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item> {
                        const SLOTS: usize = 1usize;
                        loop {
                            if self.idx + self.back_idx >= SLOTS {
                                return ::core::option::Option::None;
                            }
                            if let ::core::option::Option::Some(descent) = &mut self.front_descent {
                                let item = match descent {
                                    r#EIterEnum::Field0(it) => it.next().map(|v| E::F { inner: v }),
                                    r#EIterEnum::Phantom(_) => ::core::option::Option::None,
                                };
                                if item.is_some() {
                                    return item;
                                }
                                self.front_descent = ::core::option::Option::None;
                                self.idx += 1;
                                continue;
                            }
                            match self.idx {
                                0usize => {
                                    self.front_descent = if ::core::matches!(
                                        self.back_descent,
                                        ::core::option::Option::Some(r#EIterEnum::Field0(_))
                                    ) {
                                        self.back_descent.take()
                                    } else {
                                        ::core::option::Option::Some(
                                            r#EIterEnum::Field0(
                                                <Inner as ::strum::IntoEnumIterator>::iter(),
                                            ),
                                        )
                                    };
                                }
                                _ => return ::core::option::Option::None,
                            }
                        }
                    }
                    #[inline]
                    fn size_hint(&self) -> (usize, ::core::option::Option<usize>) {
                        const SLOTS: usize = 1usize;
                        let mut len = SLOTS.saturating_sub(self.idx + self.back_idx);
                        if self.idx <= 0usize && 0usize + self.back_idx < SLOTS {
                            let inner = match (&self.front_descent, &self.back_descent) {
                                (::core::option::Option::Some(r#EIterEnum::Field0(it)), _)
                                | (_, ::core::option::Option::Some(r#EIterEnum::Field0(it))) => {
                                    ::core::iter::ExactSizeIterator::len(it)
                                }
                                _ => {
                                    ::core::iter::ExactSizeIterator::len(
                                        &<Inner as ::strum::IntoEnumIterator>::iter(),
                                    )
                                }
                            };
                            len = len - 1 + inner;
                        }
                        (len, ::core::option::Option::Some(len))
                    }
                }
            }
        );
        assert_eq!(
            file.items[7],
            parse_quote! {
                #[automatically_derived]
                impl ::core::iter::DoubleEndedIterator for r#EIter
                where
                    Inner: ::strum::IntoEnumIterator,
                    <Inner as ::strum::IntoEnumIterator>::Iterator: ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator + ::core::clone::Clone,
                {
                    fn next_back(
                        &mut self,
                    ) -> ::core::option::Option<<Self as ::core::iter::Iterator>::Item> {
                        const SLOTS: usize = 1usize;
                        loop {
                            if self.idx + self.back_idx >= SLOTS {
                                return ::core::option::Option::None;
                            }
                            if let ::core::option::Option::Some(descent) = &mut self.back_descent {
                                let item = match descent {
                                    r#EIterEnum::Field0(it) => it.next_back().map(|v| E::F { inner: v }),
                                    r#EIterEnum::Phantom(_) => ::core::option::Option::None,
                                };
                                if item.is_some() {
                                    return item;
                                }
                                self.back_descent = ::core::option::Option::None;
                                self.back_idx += 1;
                                continue;
                            }
                            match SLOTS - 1 - self.back_idx {
                                0usize => {
                                    self.back_descent = if ::core::matches!(
                                        self.front_descent,
                                        ::core::option::Option::Some(r#EIterEnum::Field0(_))
                                    ) {
                                        self.front_descent.take()
                                    } else {
                                        ::core::option::Option::Some(
                                            r#EIterEnum::Field0(
                                                <Inner as ::strum::IntoEnumIterator>::iter(),
                                            ),
                                        )
                                    };
                                }
                                _ => return ::core::option::Option::None,
                            }
                        }
                    }
                }
            }
        );
    }

    #[test]
    fn enum_iter_without_bounds_has_no_where_clause() {
        let input = Enum::from_derive_input(&parse_quote! {
            enum E { A, B }
        })
        .unwrap();
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();

        let Item::Struct(iter) = &file.items[2] else {
            panic!("expected the iterator struct, got {:#?}", file.items[2]);
        };
        assert_eq!(iter.generics.where_clause, None);
    }

    #[test]
    fn enum_iter_user_bounds_come_after_existing_where_clause() {
        // Disabled variants don't add bounds.
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(enum_iter(bounds = "T: Clone"))]
            enum E<T> where T: Copy {
                A(T),
                #[push_strum(disabled)]
                B(u8),
            }
        })
        .unwrap();
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();

        let Item::Struct(iter) = &file.items[2] else {
            panic!("expected the iterator struct, got {:#?}", file.items[2]);
        };
        assert_eq!(
            iter.generics.where_clause,
            Some(parse_quote!(where T: Copy, T: Clone, T: ::core::default::Default))
        );
    }

    #[test]
    fn enum_iter_no_automatic_bounds() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(enum_iter(bounds(T: Clone), no_automatic_bounds))]
            enum E<T> where T: Copy {
                A(T),
                #[push_strum(flatten)]
                B(Inner),
            }
        })
        .unwrap();
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();

        let Item::Struct(iter) = &file.items[2] else {
            panic!("expected the iterator struct, got {:#?}", file.items[2]);
        };
        assert_eq!(
            iter.generics.where_clause,
            Some(parse_quote!(where T: Copy, T: Clone))
        );
    }

    #[test]
    fn enum_iter_crate_module_path() {
        let input = Enum::from_derive_input(&parse_quote! {
            #[push_strum(crate_module_path = "crate::strum")]
            enum E {
                #[push_strum(flatten)]
                A(Inner),
            }
        })
        .unwrap();
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();

        let Item::Struct(iter) = &file.items[2] else {
            panic!("expected the iterator struct, got {:#?}", file.items[2]);
        };
        assert_eq!(
            iter.generics.where_clause,
            Some(parse_quote!(
                where
                    Inner: crate::strum::IntoEnumIterator,
                    <Inner as crate::strum::IntoEnumIterator>::Iterator:
                        ::core::iter::DoubleEndedIterator
                        + ::core::iter::ExactSizeIterator
                        + ::core::clone::Clone
            ))
        );
        let Item::Impl(into_enum_iter) = &file.items[4] else {
            panic!(
                "expected the `IntoEnumIterator` impl, got {:#?}",
                file.items[4]
            );
        };
        assert_eq!(
            into_enum_iter.trait_.as_ref().unwrap().0,
            parse_quote!(crate::strum::IntoEnumIterator)
        );
    }

    #[test]
    fn enum_iter_names_and_visibility() {
        // Raw enum names are unrawed before building the iterator names.
        let input = Enum::from_derive_input(&parse_quote! {
            pub(crate) enum r#Type { A }
        })
        .unwrap();
        let file = syn::parse2::<syn::File>(derive_enum_iter(&input).unwrap()).unwrap();

        let Item::Enum(iter_enum) = &file.items[0] else {
            panic!("expected the iterator enum, got {:#?}", file.items[0]);
        };
        assert_eq!(
            iter_enum.ident,
            Ident::new_raw("TypeIterEnum", Span::call_site())
        );
        assert_eq!(iter_enum.vis, parse_quote!());

        let Item::Struct(iter) = &file.items[2] else {
            panic!("expected the iterator struct, got {:#?}", file.items[2]);
        };
        assert_eq!(iter.ident, Ident::new_raw("TypeIter", Span::call_site()));
        assert_eq!(iter.vis, parse_quote!(pub(crate)));
    }
}
