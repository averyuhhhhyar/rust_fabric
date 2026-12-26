//! Emit the owned event data once per mod, without increasing the size of an
//! unfiltered dispatch. Both selectors and the bridge use the same field order.
use crate::filters::Snapshot;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

pub(super) fn types(fields: Snapshot) -> TokenStream {
    let mut members = Vec::new();
    let mut readers = Vec::new();
    for (name, needed, ty) in [
        ("inventory", fields.inventory, quote!(InventorySnapshot)),
        ("position", fields.position, quote!([f64; 3])),
        ("velocity", fields.velocity, quote!([f64; 3])),
        ("health", fields.health, quote!(f32)),
    ] {
        let name = format_ident!("{name}");
        let read = if needed {
            members.push(quote!(#name: Option<#ty>));
            if name == "inventory" {
                quote!(
                    self.inventory
                        .clone()
                        .ok_or(jni::errors::Error::WrongObjectType)
                )
            } else {
                quote!(self.#name.ok_or(jni::errors::Error::WrongObjectType))
            }
        } else {
            // Probe builds still need a possible success path so methods on
            // the returned stacks retain their own independent field markers.
            quote!(std::hint::black_box(Err(
                jni::errors::Error::WrongObjectType
            )))
        };
        readers.push(quote!(pub fn #name(&self)->Result<#ty>{ #read }));
    }
    quote! {
        #[derive(Clone, Default)]
        #[doc(hidden)]
        pub struct EventSamples { #(#members,)* }
        impl EventSamples { #(#readers)* }
    }
}

pub(super) fn decode(fields: Snapshot, available: Snapshot) -> TokenStream {
    if fields.is_empty() {
        return quote!(EventSamples::default());
    }
    // The dispatcher's eligibility capture already consumed the mask tail.
    let mut setup = quote!(let _ = inputs.next(););
    if fields.inventory {
        setup.extend(quote! {
            let bytes = inputs.next().unwrap();
            let inventory = if bytes.is_null() {
                None
            } else {
                Some(registry::inventory_payload(frame, bytes)?)
            };
        });
    }
    let extra = fields.overflow();
    if extra > 0 {
        setup.extend(quote! {
            let value = inputs.next().unwrap();
            let mut overflow = [0_i64; #extra];
            if !value.is_null() {
                let env = frame.env.borrow();
                let array = Auto::new(env.cast_local::<jni::objects::JLongArray>(value)?);
                if array.len(&env)? != #extra {
                    return Err(jni::errors::Error::WrongObjectType);
                }
                array.get_region(&env, 0, &mut overflow)?;
            }
        });
    }

    let mut values = Vec::new();
    if available.inventory {
        values.push(if fields.inventory {
            quote!(inventory)
        } else {
            quote!(inventory: None)
        });
    }
    let mut words = (1_usize..=3)
        .map(|index| quote!(scalars[#index]))
        .chain((0..extra).map(|index| quote!(overflow[#index])));
    for (field, present, needed) in [
        ("position", available.position, fields.position),
        ("velocity", available.velocity, fields.velocity),
        ("health", available.health, fields.health),
    ] {
        if !present {
            continue;
        }
        let name = format_ident!("{field}");
        let value = if !needed {
            quote!(None)
        } else if field == "health" {
            let bits = words.next().unwrap();
            quote!(Some(f32::from_bits(#bits as u32)))
        } else {
            let components = words.by_ref().take(3);
            quote!(Some([#(f64::from_bits(#components as u64)),*]))
        };
        values.push(quote!(#name:#value));
    }
    quote!({#setup EventSamples {#(#values,)*}})
}
