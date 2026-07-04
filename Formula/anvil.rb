class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.53/anvil"
  version "0.0.53"
  sha256 "1e111a29c3dbb668a6aff276af20ce93aada3974e395dc7988b097d1c22965df"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.53"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "38447faddac5827dd54f0cc60c895fe55155720d298772d2fb45f9e8bef76cd1"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "f9b1c5129598f13e1e4db0fecd657240ecb802ce7ad1ac2c379cfc1117fc4f05"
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
