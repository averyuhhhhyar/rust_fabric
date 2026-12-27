//! Invocation-local object chains run in one native call. Only the final
//! replacement crosses back into Java. Live components retain their style,
//! siblings and exact identity throughout the callback.
use super::{
    Arguments, Error, Key, Policy, Registry, Result, Stored, add, listeners, lock_listener,
};
use fabric_bindings::Component;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, RwLock},
};

type Transform = dyn FnMut(&mut Arguments<'_, '_>) -> Result<bool> + Send;
static CHAINS: Registry<Arc<Mutex<Transform>>> = RwLock::new(BTreeMap::new());

pub(super) fn register(
    key: Key,
    edit: impl FnMut(&mut Arguments<'_, '_>) -> Result<bool> + Send + 'static,
) {
    add(&CHAINS, key, Arc::new(Mutex::new(edit)));
}

pub(super) trait Apply<'frame, 'local> {
    fn apply(self, args: &mut Arguments<'frame, 'local>) -> Result<bool>;
}

impl<'frame, 'local> Apply<'frame, 'local> for Option<Component<'frame, 'local>> {
    fn apply(self, args: &mut Arguments<'frame, 'local>) -> Result<bool> {
        let Some(next) = self else { return Ok(false) };
        // The component follows the sender for a decorator and is first
        // for client game messages, titles and subtitles.
        let slot = args
            .slots
            .iter_mut()
            .find(|s| matches!(s, Stored::Component(_)))
            .ok_or(Error::WrongObjectType)?;
        *slot = Stored::Component(next);
        Ok(true)
    }
}

pub(super) fn position([present, x, y, z]: [i64; 4]) -> Result<Option<[f64; 3]>> {
    match present {
        0 if [x, y, z] == [0; 3] => Ok(None),
        1 => Ok(Some([x, y, z].map(|bits| f64::from_bits(bits as u64)))),
        _ => Err(Error::WrongObjectType),
    }
}

impl<'frame, 'local> Apply<'frame, 'local> for Option<[f64; 3]> {
    fn apply(self, args: &mut Arguments<'frame, 'local>) -> Result<bool> {
        args.scalars = match self {
            None => [0; 4],
            Some([x, y, z]) => [
                1,
                x.to_bits() as i64,
                y.to_bits() as i64,
                z.to_bits() as i64,
            ],
        };
        Ok(true)
    }
}

pub(super) fn dispatch(
    event: i32,
    mut args: Arguments<'_, '_>,
    policy: Policy,
    nested: bool,
) -> Result<u8> {
    let original = args.scalars;
    let mut edited = false;
    listeners(&CHAINS, event).call(|f| {
        edited |= lock_listener(&f.callback, nested)?(&mut args)?;
        Ok(())
    })?;
    if !edited {
        return Ok(0);
    }
    match policy {
        Policy::ChainPosition => {
            if args.scalars == original {
                return Ok(0);
            }
            let Some(xyz) = position(args.scalars)? else {
                return Ok(2);
            };
            let (Stored::LivingEntity(entity), Stored::PositionResult(output)) =
                (&args.slots[0], &args.slots[5])
            else {
                return Err(Error::WrongObjectType);
            };
            entity.with_java(|java, _| output.set_region(java.env, 0, &xyz))?;
        }
        Policy::ChainComponent => {
            let Some(Stored::Component(value)) = args
                .slots
                .iter()
                .find(|s| matches!(s, Stored::Component(_)))
            else {
                return Err(Error::WrongObjectType);
            };
            let Stored::ObjectResult(output) = &args.slots[5] else {
                return Err(Error::WrongObjectType);
            };
            value.with_java(|java, raw| output.set_element(java.env, 0, raw))?;
        }
        _ => return Err(Error::WrongObjectType),
    }
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nullable_position_preserves_raw_bits_including_signed_zero_and_nan() -> Result<()> {
        let mut args = super::super::tests::empty_args();
        let points = [
            -0.0_f64,
            f64::from_bits(0x7ff8_0000_0000_1234),
            f64::NEG_INFINITY,
        ];
        Some(points).apply(&mut args)?;
        let actual = position(args.scalars)?.unwrap();
        assert_eq!(actual.map(f64::to_bits), points.map(f64::to_bits));
        None::<[f64; 3]>.apply(&mut args)?;
        assert_eq!(position(args.scalars)?, None);
        assert!(position([0, 0, 1, 0]).is_err());
        assert!(position([-1, 1, 2, 3]).is_err());
        Ok(())
    }
}
