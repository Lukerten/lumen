{
  mkShell,
  quickshell,
  yq-go,
}:
mkShell {
  packages = [
    quickshell
    yq-go
  ];
}
