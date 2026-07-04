class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.52/anvil"
  version "0.0.52"
  sha256 "acaa07354dee8e6be63187f23d4ce9dc914625c9f92273162d45add2e94d93d3"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.52"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "0e9d077865fe655ede13f894dcffd52ef2453d358dd34d10ebb328f2bd7b2d16"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "c27c5c57b58584ef19bd0149ecc41a3f18b574da3c2adc55a6cc12bf8e68a09f"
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
