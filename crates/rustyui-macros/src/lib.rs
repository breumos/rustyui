//! The macros of `rustyui`: `#[widget]`, `#[hook]` and `f!`.
//!
//! Generated code names its helpers as `::rustyui::...`, so it also works inside `rustyui` itself.

mod template;
mod widget;

use proc_macro::TokenStream;
use quote::quote;
use syn::{
    ItemFn, Type, parse_macro_input, parse_quote,
    visit_mut::{self, VisitMut},
};

/// Turns a function into a widget with its own state and optional props.
///
/// Parameters are passed in order. A parameter marked `#[prop]` becomes a method instead, and
/// `#[prop(default = value)]` gives it a starting value.
#[proc_macro_attribute]
pub fn widget(_: TokenStream, item: TokenStream) -> TokenStream {
    let function = parse_macro_input!(item as ItemFn);
    widget::expand(&function)
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

/// Lets a function that calls `use_*` functions run more than once in a widget.
#[proc_macro_attribute]
pub fn hook(_: TokenStream, item: TokenStream) -> TokenStream {
    let ItemFn {
        attrs,
        vis,
        sig,
        block,
    } = parse_macro_input!(item as ItemFn);
    // A closure cannot name an `impl Trait` that it returns. The compiler fills in the `_`.
    let mut output = sig.output.clone();
    InferImplTraits.visit_return_type_mut(&mut output);
    quote! {
        #(#attrs)*
        #[track_caller]
        #vis #sig {
            let _scope = ::rustyui::__private::hook_scope(::core::panic::Location::caller());
            // Directly in a `#[track_caller]` function, every `use_*` call would seem to come from
            // the caller's line, and they could not be told apart.
            #[allow(clippy::redundant_closure_call)]
            (move || #output #block)()
        }
    }
    .into()
}

struct InferImplTraits;

impl VisitMut for InferImplTraits {
    fn visit_type_mut(&mut self, ty: &mut Type) {
        if let Type::ImplTrait(_) = ty {
            *ty = parse_quote!(_);
        } else {
            visit_mut::visit_type_mut(self, ty);
        }
    }
}

/// Text with values inside, like a TypeScript template literal: `f!("Hi {user.name}")`.
///
/// Any expression can go between the braces, with a format after a colon: `{price:.2}`.
#[proc_macro]
pub fn f(input: TokenStream) -> TokenStream {
    template::expand(input.into())
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}
