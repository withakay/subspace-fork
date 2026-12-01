# About release links

## Intent

Let people browse every published release from About, including pre-releases,
without changing their update channel.

## Spec

- About keeps its **Repository on GitHub** link.
- **All releases on GitHub** opens the same repository's `/releases` page.
- Both destinations use the product's `release_repository`, including when
  automatic updates are disabled.
- Opening a link does not change the selected update channel.

## Delivery

Add a second shared `links::external` beside the repository link in the
existing build-details section. Keep the update panel unchanged. The links
retain the shared keyboard activation, accessible labels and Copy link menu.
The Component gallery opens the real About dialog.

## Tasks

- [x] Add the release link using product metadata.
- [x] Cover both destinations with a headless GPUI click test, with updates off.
- [x] Update in-app help and the component catalogue and gallery description.
