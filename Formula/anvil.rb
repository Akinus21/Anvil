class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.51/anvil"
  version "0.0.51"
  sha256 "741a77ca0a4519cf710b9b040975beb071862d56ee7cfa2332132d3f9db1dc75"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.51"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "d9dc36f7e6a893110ed8fe7d1a892e74766187b73f676e26ba9dc3832da2a67f"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "846512e6354d258c9bef0302e135bebbfe15949a0c51cad9d798a19a7c54f718"
  end

  def install
    bin.install "anvil"
  end

  def post_install
    # Create config directory
    (etc/"anvil").mkpath

    # Create data directory with plugins subdirectory
    (var/"share/anvil/plugins").mkpath

    # Create symlink in ~/.local/bin for quick access
    ( HOMEBREW_PREFIX/"local/bin" ).mkpath
    ln_sf bin/"anvil", HOMEBREW_PREFIX/"local/bin/anv"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/anvil --version")
  end
end
