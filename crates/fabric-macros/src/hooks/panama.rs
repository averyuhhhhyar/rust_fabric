//! Emit a C status-returning downcall. Every incoming pointer and length
//! is checked before constructing any Rust reference.
use super::Value;
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

pub(super) fn expand(
    hash: &str,
    name: &Ident,
    params: impl Iterator<Item = Value>,
    result: Value,
    segments: bool,
) -> TokenStream {
    let mut args = Vec::new();
    let mut checks = Vec::new();
    let mut regions = Vec::new();
    let mut slices = Vec::new();
    let mut call = Vec::new();
    for (i, ty) in params.enumerate() {
        let arg = format_ident!("a{i}");
        let abi = ty.abi();
        call.push(arg.clone());
        if !ty.desc.starts_with('[') {
            args.push(quote!(#arg: #abi));
            continue;
        }
        let len = format_ident!("n{i}");
        let region = format_ident!("__rf_region{i}");
        let writable = ty.writable;
        let (pointer, slice, empty) = if writable {
            (quote!(*mut), quote!(from_raw_parts_mut), quote!(&mut []))
        } else {
            (quote!(*const), quote!(from_raw_parts), quote!(&[]))
        };
        args.push(quote!(#arg: #pointer #abi, #len: i32));
        checks.push(quote! {
            let Some(#region) = ::fabric::__private::Segment::checked(#arg, #len, #writable) else {
                return -2;
            };
        });
        regions.push(region);
        slices.push(quote! {
            let #arg = if #len == 0 {
                #empty
            } else {
                // SAFETY: numeric FFM arguments are private copies or checked,
                // confined native segments. The linker keeps each segment alive
                // for this call. Writer alias checks precede all direct borrows.
                unsafe { ::std::slice::#slice(#arg, #len as usize) }
            };
        });
    }
    let symbol = format!("rustfabric_panama_{hash}");
    let ret = result.abi();
    let (out, write) = if result.desc == "V" {
        (quote!(), quote!())
    } else {
        checks.push(quote! {
            if __out.is_null() || !__out.is_aligned() { return -2; }
        });
        (
            quote!(__out: *mut #ret,),
            quote! {
                // SAFETY: the adapter allocated a separate aligned result
                // slot of the declared primitive type for this invocation.
                unsafe { __out.write(__value); }
            },
        )
    };
    let body = quote! {
        #(#slices)*
        let __value = #name(#(#call),*);
        #write
        0
    };
    let run = if segments {
        quote!(::fabric::__private::with_segments(&[#(#regions),*], || { #body }))
    } else {
        // The private array-copy path has a separate allocation per parameter.
        body
    };
    quote! {
        // SAFETY: the exported name is derived from the full declaration.
        // The matching Java adapter uses the same C ABI and types.
        #[unsafe(export_name = #symbol)]
        pub unsafe extern "C" fn __rustfabric_invoke(#out #(#args),*) -> i32 {
            match ::std::panic::catch_unwind(|| {
                #(#checks)*
                #run
            }) {
                Ok(status) => status,
                Err(payload) => {
                    // A panic payload may itself panic on drop.
                    ::std::mem::forget(payload);
                    -1
                }
            }
        }
    }
}
