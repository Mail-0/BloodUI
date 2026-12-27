use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, parse_quote, DeriveInput};

#[proc_macro_derive(IntoElement)]
pub fn into_element(input: TokenStream) -> TokenStream {
    let DeriveInput {
        ident,
        mut generics,
        ..
    } = parse_macro_input!(input as DeriveInput);
    generics
        .make_where_clause()
        .predicates
        .push(parse_quote!(Self: ::gpui::RenderOnce));
    let (implementation, parameters, bounds) = generics.split_for_impl();
    quote! {
        impl #implementation ::gpui::IntoElement for #ident #parameters #bounds {
            type Element = ::gpui::Component<Self>;
            fn into_element(self) -> Self::Element {
                ::gpui::Component::new(self)
            }
        }
    }
    .into()
}
