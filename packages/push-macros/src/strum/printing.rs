use darling::ast::Style;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{
    Ident, Index, Member, Token, TraitBoundModifiers, TypeParamBound, WhereClause, WherePredicate,
    ext::IdentExt, punctuated::Punctuated,
};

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
                let (str, used_fields) = to_str.as_format_args_code(bindings.iter().cloned())?;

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
                quote::quote! { write!(f, "{}", #str) }
            } else {
                let prefix = &input.prefix;
                let suffix = &input.suffix;
                let lit = format!("{prefix}{variant}{suffix}");
                quote::quote! { f.write_str(#lit) }
            };
            let fields = bindings.iter().map(|(f, b, _)| quote::quote! {#f: #b});
            Ok(quote::quote! {
                #ident::#variant { #(#fields),* } => #to_string,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    drop(add_predicate);
    let where_clause = (!where_clause.predicates.is_empty()).then_some(where_clause);

    Ok(quote::quote! {
        #[automatically_derived]
        impl #impl_generics ::core::fmt::Display for #ident #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match self {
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
