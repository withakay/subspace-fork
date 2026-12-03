# Release executable name

## Intent

Let an app publish an executable with a different name without changing its
product identity, settings directories or release archive names.

## Specification

`product::UpdateSource::executable_name` is an optional executable basename,
without `.exe`. `None` keeps `ProductDescriptor::binary_name`. `Some(name)`
selects the executable entry in release archives, the installed filename check
and the name used to remove a previous Windows executable at start-up.

The name must pass the update source's filename validation. An app selects
the value for its target platform. For a macOS bundle, the value must match
the bundle's inner executable. The override does not change the product id,
bundle id, display name, data directories, archive prefix or release stream.
It does not permit arbitrary renamed or package-manager executables to update.

## Migration

This is a source-breaking public API change. Add `executable_name: None` to
every existing `UpdateSource` struct literal to keep its previous behaviour.
The Subspace descriptor and Framework fixtures retain that default.

To use a different release filename, set `executable_name: Some("ExampleApp".into())`
in the product's update source and publish the matching executable in its
archive. Windows archives contain `ExampleApp.exe`; plain Unix archives contain
`ExampleApp`. Keep `binary_name` unchanged if the product identity must stay
the same. This does not migrate an existing installation to a new filename:
install the matching executable separately before using its updater.

## Delivery and checks

- Add the field and validate it with the existing safe-name rules.
- Use the override in the updater and start-up cleanup.
- Update public consumers without changing product defaults.
- Test rejected names, fallback behaviour, unchanged identity, package-manager
  refusal, successive verified installs and Windows zip extraction.

There is no UI change and no new dependency. Release Please owns the version
change.
