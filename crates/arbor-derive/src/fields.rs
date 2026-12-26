//! Finds the id and parent fields of a struct.

use syn::{Data, DeriveInput, Error, Field, Fields, Result};

/// The two fields that make a struct a tree node.
pub struct NodeFields<'a> {
    pub id: &'a Field,
    pub parent: &'a Field,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Id,
    Parent,
}

impl Role {
    /// The attribute that marks the field, and the field name used without one.
    const fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Id => ("id", "id"),
            Self::Parent => ("parent", "parent_id"),
        }
    }
}

impl<'a> NodeFields<'a> {
    pub fn find(input: &'a DeriveInput) -> Result<Self> {
        let fields = named_fields(input)?;
        let mut marked = Vec::new();
        for field in fields {
            for role in roles(field)? {
                marked.push((role, field));
            }
        }
        Ok(Self {
            id: pick(input, &marked, fields, Role::Id)?,
            parent: pick(input, &marked, fields, Role::Parent)?,
        })
    }
}

fn named_fields(input: &DeriveInput) -> Result<&Fields> {
    match &input.data {
        Data::Struct(data) if matches!(data.fields, Fields::Named(_)) => Ok(&data.fields),
        _ => Err(Error::new_spanned(
            &input.ident,
            "arbor derives need a struct with named fields",
        )),
    }
}

/// The roles that a field's `#[arbor(...)]` attributes give it.
fn roles(field: &Field) -> Result<Vec<Role>> {
    let mut roles = Vec::new();
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("arbor")) {
        attr.parse_nested_meta(|meta| {
            let role = [Role::Id, Role::Parent]
                .into_iter()
                .find(|role| meta.path.is_ident(role.names().0))
                .ok_or_else(|| meta.error("unknown field option: expected `id` or `parent`"))?;
            roles.push(role);
            Ok(())
        })?;
    }
    Ok(roles)
}

fn pick<'a>(
    input: &DeriveInput,
    marked: &[(Role, &'a Field)],
    fields: &'a Fields,
    role: Role,
) -> Result<&'a Field> {
    let (attribute, default) = role.names();
    let mut candidates = marked.iter().filter(|(r, _)| *r == role).map(|(_, f)| *f);
    let first = candidates.next();
    if let Some(second) = candidates.next() {
        let message = format!("`#[arbor({attribute})]` is already on another field");
        return Err(Error::new_spanned(&second.ident, message));
    }
    first
        .or_else(|| {
            fields
                .iter()
                .find(|f| f.ident.as_ref().is_some_and(|name| name == default))
        })
        .ok_or_else(|| {
            let message = format!(
                "no {attribute} field: name a field `{default}` or mark one with `#[arbor({attribute})]`"
            );
            Error::new_spanned(&input.ident, message)
        })
}
