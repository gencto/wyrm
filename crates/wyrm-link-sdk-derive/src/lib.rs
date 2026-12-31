//! `#[derive(Params)]` and `#[derive(ParamEnum)]` for
//! `wyrm_link_sdk::driver::params` (ADR 0004).
//!
//! `DriverParams` and `DriverParamEnum` are the same for a crate on `wyrm-driver-api`, which has no
//! `wyrm-link-sdk` (a driver with a component form, ADR 0086); it re-exports them as `Params` and
//! `ParamEnum`.
//!
//! Field attributes: `#[param(default = <lit>, min = <num>, max = <num>,
//! secret, dest, desc = "...", display = "...", placeholder = "...",
//! editor = "...", name = "...", enum)]` (`dest`: a field that says where
//! secrets go, see `ParamSpec::dest`; `display`: the label people see).
//!
//! `#[param(reach = "udp", port = "<field>")]` or `#[param(reach = "udp", default_port = <n>)]`:
//! the text is the address of a device, see `ParamSpec::reach` (ADR 0086); `reach = "tcp"` is the
//! same for one that the driver connects to. `#[param(reach = "serial")]`: the text is the path of
//! a serial device.
//!
//! On an enum of newtype variants (`enum Conn { Ip(IpConn), Serial(SerialConn) }`)
//! the derive makes one node kind per variant: `#[param(name = "...",
//! display = "...")]` on a variant sets its key (default: snake_case
//! variant name) and its name for people.
//!
//! * Types: `String`, `bool`, integers (`u8`..`u64`, `i8`..`i64`, `usize`,
//!   `isize`), `f32`/`f64`, any `ParamEnum` type marked `#[param(enum)]`, and
//!   any `wyrm_core::named::Named` set (`name_enum!`) marked `#[param(named)]`:
//!   the same schema and refusals as `enum`, read through `Named`.
//! * A field without `default` is required.
//! * Integer fields get bounds from their type unless `min`/`max` are given
//!   (`u64`/`usize` are capped at `i64::MAX`), so reading never fails after
//!   validation.
//!
//! Variant attribute for `ParamEnum`: `#[param(name = "...")]`; the default
//! wire name is the snake_case variant name.
//!
//! `#[derive(Args)]` (`wyrm_core::args`): one struct with named fields is an
//! action's declared parameters and the decoder of its arguments. Its output
//! names `wyrm_core` only, so a portable link (wasm32) uses it too. A field of
//! type `T` is required, `Option<T>` optional. Field attributes:
//! `#[param(name = "...", display = <text>, desc = <text>, placeholder = <text>,
//! editor = "...", secret, choice, enum, reversed, suggest = <names>,
//! min = <n>, max = <n>, trim, nonempty, flatten, absent = <value>,
//! default = <value>)]`:
//!
//! * `choice`: a `Named` type read by its name (a text parameter that lists
//!   the names; on a `Vec<T>` a list of names); `enum`: read by its index (an
//!   `enum` parameter); `reversed` lists the names last first;
//! * `suggest`: names a free text offers (any other text is still taken);
//! * `trim`: text without the white space around it (also the name of a
//!   `choice`); `nonempty`: the empty text `""` is not there (required:
//!   refused; optional: `None`), and with `trim` a text of white space too;
//! * `absent`: the value of a field that is not given, not published;
//!   `default`: the same, published as the parameter's `default`;
//! * `secret`: the password editor. The field's type must keep a secret
//!   (`wyrm_core::args::SecretArg`: `Secret`, `SecretBytes`); a `String` does
//!   not compile. A secret is never trimmed, but for a token a person pastes
//!   as one line: `secret, trim` compiles only on `SecretLine`
//!   (`wyrm_core::args::PastedSecretArg`);
//! * `flatten`: the fields of another `Args` struct are parameters of this
//!   action too. It stands alone: any other attribute beside it does not
//!   compile.
//!
//! A parameter name is one field. Two fields of one struct with the same name
//! do not compile, and neither does a name that comes a second time through
//! `flatten`: the derive writes the names as `Args::NAMES` and asserts in a
//! `const` that none repeats (`wyrm_core::args::Names`).

mod args;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::spanned::Spanned;
use syn::{parse_macro_input, Data, DeriveInput, Expr, Fields, Lit, Type, UnOp};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Str,
    Bool,
    Int { signed: bool, min: i128, max: i128 },
    Float,
    Enum,
}

fn kind_of(ty: &Type, is_enum: bool) -> syn::Result<Kind> {
    if is_enum {
        return Ok(Kind::Enum);
    }
    let Type::Path(p) = ty else {
        return Err(syn::Error::new_spanned(ty, "unsupported parameter type"));
    };
    let ident = p
        .path
        .segments
        .last()
        .map(|s| s.ident.to_string())
        .unwrap_or_default();
    let int = |signed: bool, min: i128, max: i128| Ok(Kind::Int { signed, min, max });
    let cap = i64::MAX as i128;
    match ident.as_str() {
        "String" => Ok(Kind::Str),
        "bool" => Ok(Kind::Bool),
        "f32" | "f64" => Ok(Kind::Float),
        "u8" => int(false, 0, u8::MAX as i128),
        "u16" => int(false, 0, u16::MAX as i128),
        "u32" => int(false, 0, u32::MAX as i128),
        "u64" | "usize" => int(false, 0, cap),
        "i8" => int(true, i8::MIN as i128, i8::MAX as i128),
        "i16" => int(true, i16::MIN as i128, i16::MAX as i128),
        "i32" => int(true, i32::MIN as i128, i32::MAX as i128),
        "i64" | "isize" => int(true, i64::MIN as i128, cap),
        _ => Err(syn::Error::new_spanned(
            ty,
            "unsupported parameter type; mark ParamEnum types with #[param(enum)]",
        )),
    }
}

#[derive(Default)]
struct FieldAttrs {
    default: Option<Expr>,
    min: Option<Expr>,
    max: Option<Expr>,
    secret: bool,
    dest: bool,
    desc: Option<String>,
    display: Option<String>,
    placeholder: Option<String>,
    editor: Option<Tokens>,
    name: Option<String>,
    is_enum: bool,
    /// The enum is a `wyrm_core::named::Named` set, read through that trait.
    named: bool,
    reach: Option<syn::LitStr>,
    port: Option<syn::LitStr>,
    default_port: Option<syn::LitInt>,
}

impl FieldAttrs {
    /// For an enum field: the trait its set is read through and the reader
    /// of `params::field` (`named`: a `Named` set, else a `ParamEnum`).
    fn set(&self, params: &Tokens) -> (Tokens, Tokens) {
        if self.named {
            (quote!(::wyrm_core::named::Named), quote!(named))
        } else {
            (quote!(#params::ParamEnum), quote!(enumv))
        }
    }
}

fn field_attrs(attrs: &[syn::Attribute]) -> syn::Result<FieldAttrs> {
    let mut a = FieldAttrs::default();
    for attr in attrs.iter().filter(|a| a.path().is_ident("param")) {
        attr.parse_nested_meta(|m| {
            let key = m.path.get_ident().map(ToString::to_string);
            match key.as_deref() {
                Some("default") => a.default = Some(m.value()?.parse()?),
                Some("min") => a.min = Some(m.value()?.parse()?),
                Some("max") => a.max = Some(m.value()?.parse()?),
                Some("secret") => a.secret = true,
                Some("dest") => a.dest = true,
                Some("enum") => a.is_enum = true,
                Some("named") => {
                    a.is_enum = true;
                    a.named = true;
                }
                Some("desc") => a.desc = Some(m.value()?.parse::<syn::LitStr>()?.value()),
                Some("display") => a.display = Some(m.value()?.parse::<syn::LitStr>()?.value()),
                Some("placeholder") => {
                    a.placeholder = Some(m.value()?.parse::<syn::LitStr>()?.value())
                }
                Some("editor") => a.editor = Some(editor(&m.value()?.parse::<syn::LitStr>()?)?),
                Some("name") => a.name = Some(m.value()?.parse::<syn::LitStr>()?.value()),
                Some("reach") => a.reach = Some(m.value()?.parse()?),
                Some("port") => a.port = Some(m.value()?.parse()?),
                Some("default_port") => a.default_port = Some(m.value()?.parse()?),
                _ => {
                    return Err(m.error(
                        "unknown param attribute; expected default, min, max, secret, dest, desc, \
                         display, placeholder, editor, name, enum, named, reach, port or \
                         default_port",
                    ))
                }
            }
            Ok(())
        })?;
    }
    Ok(a)
}

/// The param names of a struct.
fn names_of(fields: &syn::FieldsNamed) -> syn::Result<Vec<String>> {
    let mut names = Vec::new();
    for f in &fields.named {
        let own = f.ident.as_ref().map(ToString::to_string);
        names.extend(field_attrs(&f.attrs)?.name.or(own));
    }
    Ok(names)
}

/// `reach = "tcp"` or `"udp"` with `port` or `default_port`, or `reach = "serial"`: the call that marks the spec. `names`: the
/// fields of the struct, which `port` must be one of.
fn reach(a: &FieldAttrs, kind: Kind, names: &[String], params: &Tokens) -> syn::Result<Tokens> {
    let Some(over) = &a.reach else {
        return match (&a.port, &a.default_port) {
            (Some(p), _) => Err(syn::Error::new_spanned(p, "port goes with reach")),
            (_, Some(p)) => Err(syn::Error::new_spanned(p, "default_port goes with reach")),
            _ => Ok(Tokens::new()),
        };
    };
    // the variant of a host; a serial device is none
    let host = match over.value().as_str() {
        "tcp" => Some(quote!(Tcp)),
        "udp" => Some(quote!(Udp)),
        "serial" => None,
        _ => {
            return Err(syn::Error::new_spanned(
                over,
                "unknown reach; expected tcp, udp or serial",
            ))
        }
    };
    if kind != Kind::Str || a.secret {
        return Err(syn::Error::new_spanned(
            over,
            "reach is for a String that is no secret",
        ));
    }
    let Some(host) = host else {
        return match (&a.port, &a.default_port) {
            (None, None) => Ok(quote!(.reach(#params::Reach::Serial))),
            _ => Err(syn::Error::new_spanned(
                over,
                "a serial port has no port number",
            )),
        };
    };
    let port = match (&a.port, &a.default_port) {
        (Some(p), None) if names.contains(&p.value()) => quote!(#params::ReachPort::Param(#p)),
        (Some(p), None) => return Err(syn::Error::new_spanned(p, "no such field")),
        (None, Some(p)) => quote!(#params::ReachPort::Default(#p)),
        _ => {
            return Err(syn::Error::new_spanned(
                over,
                "reach needs one of port and default_port",
            ))
        }
    };
    Ok(quote!(.reach(#params::Reach::#host(#port))))
}

/// `editor = "textarea"`: the `wyrm_core::meta::Editor` of that wire name. A
/// name that is not in the set does not compile.
fn editor(name: &syn::LitStr) -> syn::Result<Tokens> {
    let variant =
        match name.value().as_str() {
            "password" => quote!(Password),
            "textarea" => quote!(Textarea),
            "file" => quote!(File),
            "daterange" => quote!(Daterange),
            "date" => quote!(Date),
            "duration" => quote!(Duration),
            _ => return Err(syn::Error::new_spanned(
                name,
                "unknown editor; expected password, textarea, file, daterange, date or duration",
            )),
        };
    Ok(quote!(::wyrm_core::meta::Editor::#variant))
}

/// A numeric literal (optionally negated) as text, plus whether it is an integer.
fn number(e: &Expr) -> Option<(String, bool)> {
    match e {
        Expr::Lit(l) => match &l.lit {
            Lit::Int(i) => Some((i.base10_digits().to_owned(), true)),
            Lit::Float(f) => Some((f.base10_digits().to_owned(), false)),
            _ => None,
        },
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => {
            number(&u.expr).map(|(s, i)| (format!("-{s}"), i))
        }
        Expr::Group(g) => number(&g.expr),
        Expr::Paren(p) => number(&p.expr),
        _ => None,
    }
}

fn bound(e: &Expr) -> syn::Result<Tokens> {
    let (text, _) =
        number(e).ok_or_else(|| syn::Error::new_spanned(e, "expected a number literal"))?;
    let v: f64 = text
        .parse()
        .map_err(|_| syn::Error::new_spanned(e, "bad number"))?;
    Ok(quote!(#v))
}

fn default_value(e: &Expr, kind: Kind) -> syn::Result<Tokens> {
    let err = |what: &str| syn::Error::new_spanned(e, format!("default must be {what}"));
    match kind {
        Kind::Str | Kind::Enum => match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Str(s) => Ok(quote!(::wyrm_core::Value::Str(::std::string::String::from(#s)))),
                _ => Err(err("a string literal")),
            },
            _ => Err(err("a string literal")),
        },
        Kind::Bool => match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Bool(b) => Ok(quote!(::wyrm_core::Value::Bool(#b))),
                _ => Err(err("true or false")),
            },
            _ => Err(err("true or false")),
        },
        Kind::Float => {
            let (text, _) = number(e).ok_or_else(|| err("a number literal"))?;
            let v: f64 = text.parse().map_err(|_| err("a number literal"))?;
            Ok(quote!(::wyrm_core::Value::Float(#v)))
        }
        Kind::Int { min, max, .. } => {
            let (text, is_int) = number(e).ok_or_else(|| err("an integer literal"))?;
            if !is_int {
                return Err(err("an integer literal"));
            }
            let v: i128 = text.parse().map_err(|_| err("an integer literal"))?;
            if v < min || v > max {
                return Err(err("within the range of the field type"));
            }
            if v >= 0 {
                let v = v as u64;
                Ok(quote!(::wyrm_core::Value::UInt(#v)))
            } else {
                let v = v as i64;
                Ok(quote!(::wyrm_core::Value::Int(#v)))
            }
        }
    }
}

/// `#[derive(Args)]` on a struct with named fields (`wyrm_core::args::Args`).
#[proc_macro_derive(Args, attributes(param))]
pub fn derive_args(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    args::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// The crate the generated code names: a native link depends on the SDK, a portable driver on
/// the driver API alone (ADR 0086). One type under two paths.
#[derive(Clone, Copy)]
enum Root {
    Sdk,
    Api,
}

impl Root {
    fn params(self) -> Tokens {
        match self {
            Root::Sdk => quote!(::wyrm_link_sdk::driver::params),
            Root::Api => quote!(::wyrm_driver_api::params),
        }
    }

    /// Where `LinkError` and its `Result` are.
    fn api(self) -> Tokens {
        match self {
            Root::Sdk => quote!(::wyrm_link_sdk),
            Root::Api => quote!(::wyrm_driver_api::error),
        }
    }
}

/// `#[derive(Params)]` of `wyrm-driver-api`, which exports it under that name.
#[proc_macro_derive(DriverParams, attributes(param))]
pub fn derive_driver_params(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_params(Root::Api, &input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// `#[derive(ParamEnum)]` of `wyrm-driver-api`, which exports it under that name.
#[proc_macro_derive(DriverParamEnum, attributes(param))]
pub fn derive_driver_param_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_enum(Root::Api, &input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// `#[derive(Params)]` on a struct with named fields.
#[proc_macro_derive(Params, attributes(param))]
pub fn derive_params(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_params(Root::Sdk, &input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_params(root: Root, input: &DeriveInput) -> syn::Result<Tokens> {
    if !input.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "#[derive(Params)] does not support generics",
        ));
    }
    let data = match &input.data {
        Data::Struct(d) => d,
        Data::Enum(e) => return expand_kinds(root, input, e),
        Data::Union(_) => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "#[derive(Params)] needs a struct or an enum of newtype variants",
            ))
        }
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "#[derive(Params)] needs named fields",
        ));
    };
    let params = root.params();
    let api = root.api();
    let (mut specs, mut reads, mut writes) = (Vec::new(), Vec::new(), Vec::new());
    let names = names_of(fields)?;
    for f in &fields.named {
        let Some(ident) = f.ident.as_ref() else {
            return Err(syn::Error::new_spanned(
                f,
                "#[derive(Params)] needs named fields",
            ));
        };
        let ty = &f.ty;
        let a = field_attrs(&f.attrs)?;
        let (set, read) = a.set(&params);
        let kind = kind_of(ty, a.is_enum)?;
        let name = a.name.clone().unwrap_or_else(|| ident.to_string());
        let tc = match kind {
            Kind::Str => quote!(::wyrm_core::TypeCode::String),
            Kind::Bool => quote!(::wyrm_core::TypeCode::Bool),
            Kind::Int { .. } | Kind::Float => quote!(::wyrm_core::TypeCode::Number),
            Kind::Enum => quote!(::wyrm_core::TypeCode::Enum),
        };
        let mut spec = quote!(#params::ParamSpec::new(#name, #tc));
        if kind == Kind::Enum {
            spec = quote!(#spec.one_of(<#ty as #set>::NAMES));
        }
        if let Some(d) = &a.default {
            let v = default_value(d, kind)?;
            spec = quote!(#spec.default(#v));
        }
        match kind {
            Kind::Int { min, max, .. } => {
                let lo = match &a.min {
                    Some(e) => bound(e)?,
                    None => {
                        let v = min as f64;
                        quote!(#v)
                    }
                };
                let hi = match &a.max {
                    Some(e) => bound(e)?,
                    None => {
                        let v = max as f64;
                        quote!(#v)
                    }
                };
                spec = quote!(#spec.bounds(#lo, #hi));
            }
            Kind::Float => match (&a.min, &a.max) {
                (None, None) => {}
                (lo, hi) => {
                    let lo = lo
                        .as_ref()
                        .map(bound)
                        .transpose()?
                        .unwrap_or(quote!(f64::MIN));
                    let hi = hi
                        .as_ref()
                        .map(bound)
                        .transpose()?
                        .unwrap_or(quote!(f64::MAX));
                    spec = quote!(#spec.bounds(#lo, #hi));
                }
            },
            _ => {
                if let Some(e) = a.min.as_ref().or(a.max.as_ref()) {
                    return Err(syn::Error::new_spanned(e, "min/max only apply to numbers"));
                }
            }
        }
        if a.secret {
            spec = quote!(#spec.secret());
        }
        if a.dest {
            spec = quote!(#spec.dest());
        }
        if let Some(d) = &a.desc {
            spec = quote!(#spec.desc(#d));
        }
        if let Some(d) = &a.display {
            spec = quote!(#spec.display(#d));
        }
        if let Some(d) = &a.placeholder {
            spec = quote!(#spec.placeholder(#d));
        }
        if let Some(d) = &a.editor {
            spec = quote!(#spec.editor(#d));
        }
        let mark = reach(&a, kind, &names, &params)?;
        spec = quote!(#spec #mark);
        specs.push(spec);

        reads.push(match kind {
            Kind::Str => quote!(#ident: #params::field::string(m, #name)?),
            Kind::Bool => quote!(#ident: #params::field::bool(m, #name)?),
            Kind::Int { .. } => quote!(#ident: #params::field::int::<#ty>(m, #name)?),
            Kind::Float => quote!(#ident: #params::field::f64(m, #name)? as #ty),
            Kind::Enum => quote!(#ident: #params::field::#read::<#ty>(m, #name)?),
        });
        let value = written(kind, ident, &set, &params);
        writes.push(quote!(m.insert(::std::string::String::from(#name), #value);));
    }
    let ident = &input.ident;
    Ok(quote! {
        impl #params::Params for #ident {
            fn schema() -> ::std::vec::Vec<#params::ParamSpec> {
                ::std::vec![#(#specs),*]
            }
            fn from_map(
                m: &::std::collections::BTreeMap<::std::string::String, ::wyrm_core::Value>,
            ) -> #api::Result<Self> {
                ::std::result::Result::Ok(Self { #(#reads),* })
            }
            fn to_map(&self) -> ::std::collections::BTreeMap<::std::string::String, ::wyrm_core::Value> {
                let mut m = ::std::collections::BTreeMap::new();
                #(#writes)*
                m
            }
        }
    })
}

/// The field `ident` as a `Value`.
fn written(kind: Kind, ident: &syn::Ident, set: &Tokens, params: &Tokens) -> Tokens {
    match kind {
        Kind::Str => quote!(::wyrm_core::Value::Str(::std::clone::Clone::clone(&self.#ident))),
        Kind::Bool => quote!(::wyrm_core::Value::Bool(self.#ident)),
        Kind::Float => quote!(::wyrm_core::Value::Float(self.#ident as f64)),
        Kind::Int { .. } => quote!(#params::field::whole(self.#ident)),
        Kind::Enum => quote!(::wyrm_core::Value::Str(::std::string::String::from(
            #set::name(self.#ident)
        ))),
    }
}

/// `#[derive(Params)]` on an enum: one node kind per newtype variant.
fn expand_kinds(root: Root, input: &DeriveInput, e: &syn::DataEnum) -> syn::Result<Tokens> {
    let params = root.params();
    let api = root.api();
    let ident = &input.ident;
    let mut kinds = Vec::new();
    let mut ids = Vec::new();
    let mut vars = Vec::new();
    let mut inners = Vec::new();
    for v in &e.variants {
        let Fields::Unnamed(f) = &v.fields else {
            return Err(syn::Error::new_spanned(
                v,
                "a node kind is a newtype variant: Kind(Params)",
            ));
        };
        if f.unnamed.len() != 1 {
            return Err(syn::Error::new_spanned(
                v,
                "a node kind is a newtype variant: Kind(Params)",
            ));
        }
        let inner = &f.unnamed[0].ty;
        let a = field_attrs(&v.attrs)?;
        let id = a
            .name
            .clone()
            .unwrap_or_else(|| snake(&v.ident.to_string()));
        let display = a.display.clone().unwrap_or_default();
        kinds.push(quote!(#params::Kind {
            id: #id,
            display: #display,
            schema: <#inner as #params::Params>::schema(),
        }));
        ids.push(id);
        vars.push(&v.ident);
        inners.push(inner);
    }
    let (Some(first_var), Some(first_inner)) = (vars.first(), inners.first()) else {
        return Err(syn::Error::new_spanned(
            ident,
            "#[derive(Params)] needs at least one kind",
        ));
    };
    Ok(quote! {
        impl #params::Params for #ident {
            fn schema() -> ::std::vec::Vec<#params::ParamSpec> {
                <#first_inner as #params::Params>::schema()
            }
            fn from_map(
                m: &::std::collections::BTreeMap<::std::string::String, ::wyrm_core::Value>,
            ) -> #api::Result<Self> {
                ::std::result::Result::Ok(Self::#first_var(<#first_inner as #params::Params>::from_map(m)?))
            }
            fn to_map(&self) -> ::std::collections::BTreeMap<::std::string::String, ::wyrm_core::Value> {
                match self {
                    #(Self::#vars(x) => <#inners as #params::Params>::to_map(x),)*
                }
            }
            fn kinds() -> ::std::vec::Vec<#params::Kind> {
                ::std::vec![#(#kinds),*]
            }
            fn kind(&self) -> &'static str {
                match self {
                    #(Self::#vars(_) => #ids,)*
                }
            }
            fn from_kind_map(
                kind: &str,
                m: &::std::collections::BTreeMap<::std::string::String, ::wyrm_core::Value>,
            ) -> #api::Result<Self> {
                match kind {
                    #(#ids => ::std::result::Result::Ok(Self::#vars(<#inners as #params::Params>::from_map(m)?)),)*
                    other => ::std::result::Result::Err(#api::LinkError::invalid_parameter(
                        ::std::format!("kind: unknown {other:?}"),
                    )),
                }
            }
        }
    })
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let prev_lower =
                i > 0 && (chars[i - 1].is_lowercase() || chars[i - 1].is_ascii_digit());
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            if i > 0 && (prev_lower || (next_lower && chars[i - 1].is_uppercase())) {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

/// `#[derive(ParamEnum)]` on a fieldless enum (it must also be `Copy`).
#[proc_macro_derive(ParamEnum, attributes(param))]
pub fn derive_param_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_enum(Root::Sdk, &input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_enum(root: Root, input: &DeriveInput) -> syn::Result<Tokens> {
    let Data::Enum(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "#[derive(ParamEnum)] needs an enum",
        ));
    };
    let mut names = Vec::new();
    let mut idents = Vec::new();
    for v in &data.variants {
        if !matches!(v.fields, Fields::Unit) {
            return Err(syn::Error::new(
                v.span(),
                "ParamEnum variants must have no fields",
            ));
        }
        let mut name = snake(&v.ident.to_string());
        for attr in v.attrs.iter().filter(|a| a.path().is_ident("param")) {
            attr.parse_nested_meta(|m| {
                match m.path.get_ident().map(ToString::to_string).as_deref() {
                    Some("name") => {
                        name = m.value()?.parse::<syn::LitStr>()?.value();
                        Ok(())
                    }
                    _ => Err(m.error("expected name = \"...\"")),
                }
            })?;
        }
        if names.contains(&name) {
            return Err(syn::Error::new(
                v.span(),
                format!("duplicate name {name:?}"),
            ));
        }
        names.push(name);
        idents.push(&v.ident);
    }
    let ident = &input.ident;
    let params = root.params();
    Ok(quote! {
        impl #params::ParamEnum for #ident {
            const NAMES: &'static [&'static str] = &[#(#names),*];
            fn from_name(s: &str) -> ::std::option::Option<Self> {
                match s {
                    #(#names => ::std::option::Option::Some(Self::#idents),)*
                    _ => ::std::option::Option::None,
                }
            }
            fn name(self) -> &'static str {
                match self {
                    #(Self::#idents => #names,)*
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn snake_case() {
        assert_eq!(super::snake("Holding"), "holding");
        assert_eq!(super::snake("U32WSwap"), "u32_w_swap");
        assert_eq!(super::snake("WriteMultiple"), "write_multiple");
        assert_eq!(super::snake("RTU"), "rtu");
    }
}
