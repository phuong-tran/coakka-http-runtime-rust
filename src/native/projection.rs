//! The input event remains leased for the entire projection. Return only
//! owned Rust bytes, including non-UTF-8 fields, duplicates and embedded NULs.
use super::{check, ffi::*};
use crate::{Error, Handler, Invocation, Request, Result};

type Event = coakka_http_host_request_event_t;

pub(super) fn copy(value: coakka_http_host_bytes_t) -> Result<Vec<u8>> {
    if value.size == 0 {
        return Ok(Vec::new());
    }
    if value.data.is_null() || value.size > isize::MAX as usize {
        return Err(Error::Projection("invalid native byte span"));
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(value.size)?;
    // SAFETY: private callers pass only Core spans from the live, immutable
    // event. All nonempty spans have one allocation valid through release.
    bytes.extend_from_slice(unsafe { std::slice::from_raw_parts(value.data, value.size) });
    Ok(bytes)
}

pub(super) fn fields<T: Default, U>(
    event: &Event,
    count: u32,
    read: unsafe extern "C" fn(*const Event, u32, *mut T) -> u8,
    owned: impl Fn(T) -> Result<U>,
) -> Result<Vec<U>> {
    let mut result = Vec::new();
    result.try_reserve_exact(count as usize)?;
    for index in 0..count {
        let mut item = T::default();
        // SAFETY: the count and accessor come from the same live view. An
        // indexed refusal invalidates the entire projection, never a prefix.
        if unsafe { read(event, index, &mut item) } == 0 {
            return Err(Error::Projection("indexed field unavailable"));
        }
        result.push(owned(item)?);
    }
    Ok(result)
}

pub(super) fn prepare<'a>(event: &Event, handlers: &'a [Handler]) -> Result<Invocation<'a>> {
    let mut view = coakka_http_host_request_view_t::default();
    read_view(event, &mut view)?;
    if view.body_delivery != RUST_HTTP_INLINE {
        return Err(Error::Projection("unexpected streamed body"));
    }
    // Resolve only the binding captured by Core. A no-input route still
    // requires a valid inline event, but needs no Rust copies of its fields.
    let Some(handler) = event
        .handler_binding_id
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| handlers.get(index))
    else {
        return Err(Error::Projection("unknown binding"));
    };
    match handler {
        Handler::WithRequest(f) => Ok(Invocation::WithRequest(f.as_ref(), owned(event, &view)?)),
        Handler::WithoutRequest(f) => Ok(Invocation::WithoutRequest(f.as_ref())),
    }
}

pub(super) fn view(event: &Event) -> Result<coakka_http_host_request_view_t> {
    let mut view = coakka_http_host_request_view_t::default();
    read_view(event, &mut view)?;
    Ok(view)
}

fn read_view(event: &Event, view: &mut coakka_http_host_request_view_t) -> Result<()> {
    // SAFETY: the reader owns the output and holds the event lease.
    // The spans in a successful view are valid only until release.
    unsafe {
        coakka_http_host_request_view_init(view);
        check(coakka_http_host_request_view(event, view))
    }
}

pub(super) fn owned(event: &Event, view: &coakka_http_host_request_view_t) -> Result<Request> {
    let header = |field: coakka_http_host_header_t| Ok((copy(field.name)?, copy(field.value)?));
    Ok(Request {
        method: copy(view.method)?,
        scheme: copy(view.scheme)?,
        authority: copy(view.authority)?,
        target: copy(view.target)?,
        body: copy(view.body)?,
        headers: fields(
            event,
            view.header_count,
            coakka_http_host_request_header,
            header,
        )?,
        trailers: fields(
            event,
            view.trailer_count,
            coakka_http_host_request_trailer,
            header,
        )?,
        path_parameters: fields(
            event,
            view.path_parameter_count,
            coakka_http_host_request_path_parameter,
            |field| Ok((copy(field.name)?, copy(field.encoded_value)?)),
        )?,
        query: fields(
            event,
            view.query_parameter_count,
            coakka_http_host_request_query_parameter,
            |field| {
                let value = (field.has_value != 0)
                    .then(|| copy(field.encoded_value))
                    .transpose()?;
                Ok((copy(field.encoded_key)?, value))
            },
        )?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_refuses_impossible_spans_before_reading() {
        let mut value = coakka_http_host_bytes_t::default();
        assert!(copy(value).unwrap().is_empty());
        value.size = 1;
        assert!(matches!(copy(value), Err(Error::Projection(_))));
        value.data = b"x".as_ptr();
        value.size = usize::MAX;
        assert!(matches!(copy(value), Err(Error::Projection(_))));
    }

    #[test]
    fn indexed_refusal_discards_partial_projection() {
        unsafe extern "C" fn first_only(_: *const Event, index: u32, _: *mut u8) -> u8 {
            u8::from(index == 0)
        }
        let result = fields(&Event::default(), 2, first_only, Ok);
        assert!(matches!(result, Err(Error::Projection(_))));
    }
}
