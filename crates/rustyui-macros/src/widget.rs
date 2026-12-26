//! `#[widget]`: a function becomes a props struct, a constructor and a method per optional prop.

use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{
    Attribute, Error, Expr, ExprLit, FnArg, GenericArgument, Ident, ItemFn, Lit, Meta, Pat,
    PatType, PathArguments, Result, Token, Type,
};

pub fn expand(function: &ItemFn) -> Result<TokenStream> {
    let signature = &function.sig;
    if !signature.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &signature.generics,
            "a #[widget] cannot have type or lifetime parameters. Use concrete types for its props",
        ));
    }
    if let Some(asyncness) = &signature.asyncness {
        return Err(Error::new_spanned(
            asyncness,
            "a #[widget] cannot be async. Load data with use_resource",
        ));
    }

    let props = signature
        .inputs
        .iter()
        .map(Prop::parse)
        .collect::<Result<Vec<_>>>()?;
    let (visibility, name) = (&function.vis, &signature.ident);
    let (output, body, attributes) = (&signature.output, &function.block, &function.attrs);
    let struct_name = struct_name(name);
    let (lints, allowed): (Vec<_>, Vec<_>) = attributes.iter().filter_map(lint).unzip();
    let attributes = attributes.iter().filter(|attr| lint(attr).is_none());

    let names: Vec<_> = props.iter().map(|prop| &prop.name).collect();
    let fields = props.iter().map(Prop::field);
    let initial_values = props.iter().map(Prop::initial_value);
    let setters = props.iter().filter_map(|prop| prop.setter(visibility));
    let render_params = props.iter().map(Prop::render_param);
    let callback_bindings = props.iter().filter_map(Prop::callback_binding);

    let required: Vec<_> = props.iter().filter(|prop| prop.default.is_none()).collect();
    let text_kinds = required.iter().filter_map(|prop| prop.text_kind());
    let params = required.iter().map(|prop| {
        let (name, accepted) = (&prop.name, accepted_type(&prop.ty, &prop.name));
        quote!(#name: #accepted)
    });

    Ok(quote! {
        #(#attributes)*
        #(#allowed)*
        #[allow(non_camel_case_types, clippy::redundant_field_names, clippy::too_many_arguments)]
        #visibility fn #name<#(#text_kinds),*>(#(#params),*) -> #struct_name {
            #struct_name { #(#initial_values),* }
        }

        #[doc(hidden)]
        #[must_use = "a widget is only drawn when it is returned or placed inside another widget"]
        #visibility struct #struct_name { #(#fields),* }

        #[allow(dead_code)]
        impl #struct_name { #(#setters)* }

        impl ::rustyui::__private::Widget for #struct_name {
            fn build(
                self,
                _: &mut ::rustyui::__private::Window,
                _: &mut ::rustyui::__private::App,
            ) -> ::rustyui::AnyView {
                #[allow(clippy::too_many_arguments)]
                #(#lints)*
                fn __rustyui_render(#(#render_params),*) #output #body
                let #struct_name { #(#names),* } = self;
                #(#callback_bindings)*
                ::rustyui::View::view(__rustyui_render(#(#names),*))
            }
        }

        impl ::rustyui::View for #struct_name {
            fn view(self) -> ::rustyui::AnyView { ::rustyui::__private::mount(self) }
        }
    })
}

/// For an attribute that sets the level of a lint: the attribute, which goes on the body, and what
/// the generated constructor gets. `expect` becomes `allow` there, as only one can meet it.
fn lint(attribute: &Attribute) -> Option<(&Attribute, Attribute)> {
    let levels = ["allow", "expect", "warn", "deny", "forbid"];
    let level = attribute.path().get_ident()?;
    if !levels.iter().any(|known| level == known) {
        return None;
    }
    let mut constructor = attribute.clone();
    if let (true, Meta::List(list)) = (level == "expect", &mut constructor.meta) {
        list.path = syn::parse_quote!(allow);
    }
    Some((attribute, constructor))
}

/// `todo_row` becomes `TodoRowWidget`. The suffix leaves `TodoRow` free for the app's own data.
fn struct_name(function: &Ident) -> Ident {
    let mut name = String::new();
    for word in function.to_string().trim_start_matches("r#").split('_') {
        let mut letters = word.chars();
        name.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        name.push_str(letters.as_str());
    }
    format_ident!("{name}Widget", span = function.span())
}

struct Prop {
    name: Ident,
    mutability: Option<Token![mut]>,
    ty: Type,
    docs: Vec<Attribute>,
    /// The starting value of an optional prop. `None` means the caller has to pass it.
    default: Option<TokenStream>,
}

impl Prop {
    fn parse(input: &FnArg) -> Result<Self> {
        let FnArg::Typed(PatType { attrs, pat, ty, .. }) = input else {
            return Err(Error::new_spanned(input, "a #[widget] cannot take self"));
        };
        let Pat::Ident(pattern) = &**pat else {
            return Err(Error::new_spanned(pat, "a prop needs a plain name"));
        };
        if let Type::Reference(reference) = &**ty
            && reference
                .lifetime
                .as_ref()
                .is_none_or(|lifetime| lifetime.ident != "static")
        {
            return Err(Error::new_spanned(
                ty,
                "a #[widget] keeps its props, so it cannot borrow them. Use String instead of &str, \
                 or leave out #[widget] if this function has no state and no #[prop]",
            ));
        }
        if let Type::ImplTrait(_) = &**ty {
            return Err(Error::new_spanned(
                ty,
                "a prop needs a concrete type. Use Callback for events and Children for content",
            ));
        }

        let mut default = None;
        for attribute in attrs.iter().filter(|attr| attr.path().is_ident("prop")) {
            default = Some(prop_default(attribute, ty)?);
        }
        Ok(Self {
            name: pattern.ident.clone(),
            mutability: pattern.mutability,
            ty: (**ty).clone(),
            docs: attrs
                .iter()
                .filter(|attr| attr.path().is_ident("doc"))
                .cloned()
                .collect(),
            default,
        })
    }

    fn field(&self) -> TokenStream {
        let (name, ty) = (&self.name, &self.ty);
        quote!(#name: #ty)
    }

    fn initial_value(&self) -> TokenStream {
        let name = &self.name;
        let value = self
            .default
            .clone()
            .unwrap_or_else(|| stored_value(&self.ty, name));
        quote!(#name: #value)
    }

    /// The method that sets an optional prop.
    fn setter(&self, visibility: &syn::Visibility) -> Option<TokenStream> {
        self.default.as_ref()?;
        let (name, docs) = (&self.name, &self.docs);
        // An `Option<T>` prop is set with a plain `T`.
        let option = type_argument(&self.ty, "Option").flatten();
        let ty = option.unwrap_or(&self.ty);
        let (accepted, value) = (accepted_type(ty, name), stored_value(ty, name));
        let value = if option.is_some() {
            quote!(::core::option::Option::Some(#value))
        } else {
            value
        };
        let kind = text_kind(ty, name).into_iter();
        Some(quote! {
            #(#docs)*
            #[allow(non_camel_case_types)]
            #visibility fn #name<#(#kind),*>(mut self, #name: #accepted) -> Self {
                self.#name = #value;
                self
            }
        })
    }

    /// How the widget's own code sees the prop: a callback is an ordinary copyable function.
    fn render_param(&self) -> TokenStream {
        let (mutability, name, ty) = (self.mutability, &self.name, &self.ty);
        match type_argument(ty, "Callback") {
            Some(argument) => {
                quote!(#mutability #name: impl Fn(#argument) + Copy + 'static)
            }
            None => quote!(#mutability #name: #ty),
        }
    }

    /// Swaps a callback prop for a copyable function that always calls the newest one.
    fn callback_binding(&self) -> Option<TokenStream> {
        let name = &self.name;
        let argument = type_argument(&self.ty, "Callback")?;
        let call = match argument {
            Some(ty) => quote!(move |value: #ty| latest.call(value)),
            None => quote!(move || latest.call(())),
        };
        Some(quote! {
            let #name = {
                let latest = ::rustyui::__private::latest(stringify!(#name), #name);
                #call
            };
        })
    }

    fn text_kind(&self) -> Option<Ident> {
        text_kind(&self.ty, &self.name)
    }
}

/// Reads `#[prop]` or `#[prop(default = value)]`. A `String` prop takes a plain `"text"`.
fn prop_default(attribute: &Attribute, ty: &Type) -> Result<TokenStream> {
    let is_string = type_argument(ty, "String").is_some();
    let mut default = quote!(::core::default::Default::default());
    if !matches!(attribute.meta, Meta::Path(_)) {
        attribute.parse_nested_meta(|meta| {
            if !meta.path.is_ident("default") {
                return Err(meta.error("write #[prop] or #[prop(default = value)]"));
            }
            let value = meta.value()?.parse::<Expr>()?;
            default = match &value {
                Expr::Lit(ExprLit {
                    lit: Lit::Str(text),
                    ..
                }) if is_string => {
                    quote!(::std::string::String::from(#text))
                }
                _ => value.into_token_stream(),
            };
            Ok(())
        })?;
    }
    Ok(default)
}

/// Finds `Name<T>` by its last path segment: `Some(Some(T))`, or `Some(None)` for a bare `Name`.
fn type_argument<'a>(ty: &'a Type, name: &str) -> Option<Option<&'a Type>> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != name {
        return None;
    }
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return Some(None);
    };
    Some(arguments.args.iter().find_map(|argument| match argument {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    }))
}

/// A text prop needs one more type parameter, which tells one value from a group of values.
fn text_kind(ty: &Type, name: &Ident) -> Option<Ident> {
    type_argument(ty, "String").map(|_| format_ident!("Kind_{name}"))
}

/// What a caller may pass for a prop of this type.
fn accepted_type(ty: &Type, name: &Ident) -> TokenStream {
    if let Some(kind) = text_kind(ty, name) {
        return quote!(impl ::rustyui::IntoText<#kind>);
    }
    if type_argument(ty, "Bind").is_some() {
        return quote!(impl ::core::convert::Into<#ty>);
    }
    if type_argument(ty, "Children").is_some() {
        return quote!(impl ::rustyui::IntoChildren);
    }
    match type_argument(ty, "Callback") {
        Some(argument) => quote!(impl Fn(#argument) + 'static),
        None => quote!(#ty),
    }
}

/// Turns what the caller passed into what the widget stores.
fn stored_value(ty: &Type, name: &Ident) -> TokenStream {
    if type_argument(ty, "String").is_some() {
        return quote!(::rustyui::IntoText::into_text(#name));
    }
    if type_argument(ty, "Bind").is_some() {
        return quote!(::core::convert::Into::into(#name));
    }
    if type_argument(ty, "Children").is_some() {
        return quote!(::rustyui::IntoChildren::into_children(#name));
    }
    match type_argument(ty, "Callback") {
        Some(Some(_)) => quote!(::rustyui::Callback::new(#name)),
        Some(None) => quote!(::rustyui::Callback::new(move |()| #name())),
        None => quote!(#name),
    }
}
