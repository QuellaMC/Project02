# p02-phone

The apps in `catalog/` are those published to the App Store's catalog,
tested here as the Clock is. Publishing version `V` of one copies its file
to `apps/<id>/V.js` in the catalog's repository and adds its entry there
with the file's SHA-256. A published version's file never changes: a
change is a new version.
