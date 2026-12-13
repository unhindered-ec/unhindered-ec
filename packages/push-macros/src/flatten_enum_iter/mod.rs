use quote::quote;
use syn::{Data, DeriveInput, Fields};

pub fn derive_flatten_enum_iter(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "`FlattenEnumIter` supports only enums",
        ));
    };

    let parts = data
        .variants
        .iter()
        .map(|variant| {
            let ident = &variant.ident;
            let flatten = variant
                .attrs
                .iter()
                .any(|attr| attr.path().is_ident("flatten"));
            match &variant.fields {
                Fields::Unit if !flatten => Ok(quote! { [Self::#ident] }),
                Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                    let ty = &fields.unnamed[0].ty;
                    Ok(if flatten {
                        quote! { <#ty as ::strum::IntoEnumIterator>::iter().map(Self::#ident) }
                    } else {
                        quote! { [Self::#ident(::core::default::Default::default())] }
                    })
                }
                _ => Err(syn::Error::new_spanned(
                    variant,
                    "expected a unit variant, or a variant with one unnamed field",
                )),
            }
        })
        .collect::<syn::Result<Vec<_>>>()?;

    Ok(quote! {
        impl #impl_generics ::strum::IntoEnumIterator for #name #ty_generics #where_clause {
            type Iterator = ::std::vec::IntoIter<Self>;

            fn iter() -> Self::Iterator {
                let mut all = ::std::vec::Vec::new();
                #( all.extend(#parts); )*
                all.into_iter()
            }
        }
    })
}
