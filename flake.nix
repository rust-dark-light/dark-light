{
  inputs = {
    nixpkgs.url = "github:cachix/devenv-nixpkgs/rolling";
    systems.url = "github:nix-systems/default";
    devenv.url = "github:cachix/devenv";
    devenv.inputs.nixpkgs.follows = "nixpkgs";

    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs = {
      nixpkgs.follows = "nixpkgs";
    };

  };
  nixConfig = {
    extra-trusted-public-keys = "devenv.cachix.org-1:w1cLUi8dv3hnoSPGAuibQv+f9TZLr6cv/Hm9XgU50cw=";
    extra-substituters = "https://devenv.cachix.org";
  };
  outputs =
    {
      self,
      nixpkgs,
      devenv,
      systems,
      ...
    }@inputs:
    let
      forEachSystem = nixpkgs.lib.genAttrs (import systems);

      ndkVersion = "27.1.12297006";
    in
    {
      devShells = forEachSystem (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            config = {
              allowUnfree = true;
              android_sdk.accept_license = true;
            };
          };

          android = pkgs.androidenv.composeAndroidPackages {
            platformVersions = [
              "33"
              "35"
            ];
            buildToolsVersions = [ "35.0.0" ];
            includeNDK = true;
            ndkVersions = [ ndkVersion ];
          };
          sdk = "${android.androidsdk}/libexec/android-sdk";
          ndk = "${sdk}/ndk/${ndkVersion}";

        in
        {
          default = devenv.lib.mkShell {
            inherit inputs pkgs;
            modules = [
              {
                languages.rust.enable = true;
                # Wild is not mature enough for mobile platforms.
                languages.rust.mold.enable = pkgs.stdenv.isLinux;
                languages.rust.channel = "stable";
                languages.rust.targets = [
                  "aarch64-linux-android"
                  "armv7-linux-androideabi"
                  "x86_64-linux-android"
                  "i686-linux-android"
                ];
                # https://devenv.sh/reference/options/
                packages = [
                  pkgs.cargo-apk
                  pkgs.jdk17
                  android.androidsdk
                ];
                enterShell = "";
                env = {
                  RUST_LOG = "info";

                  ANDROID_HOME = sdk;
                  ANDROID_SDK_ROOT = sdk; # Deprecated
                  ANDROID_NDK_ROOT = ndk;
                  ANDROID_NDK_HOME = ndk;
                };
              }
            ];
          };
        }
      );
    };
}
