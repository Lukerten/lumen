{
  lib,
  directory ? ../../src/modules,
  manifest ? "module.json",
}:
with lib; let
  moduleDir = directory;

  folderNames = attrNames (filterAttrs (name: type: type == "directory" && pathExists (moduleDir + "/${name}/${manifest}")) (builtins.readDir moduleDir));

  readSpec = folder: let
    spec = builtins.fromJSON (builtins.readFile (moduleDir + "/${folder}/${manifest}"));
  in
    if spec.slug != folder
    then throw "lumen module folder ${folder} declares slug ${spec.slug}"
    else spec;

  capitalize = s: toUpper (substring 0 1 s) + substring 1 (stringLength s) s;

  typeNameOf = slug: concatMapStrings capitalize (splitString "-" slug) + "Module";

  moduleOf = folder: let
    spec = readSpec folder;
  in
    nameValuePair spec.slug {
      inherit folder;
      typeName = typeNameOf spec.slug;
      inherit (spec) config;
    };
in {
  modules = listToAttrs (map moduleOf folderNames);
}
