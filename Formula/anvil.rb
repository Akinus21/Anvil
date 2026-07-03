class  < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.40/anvil"
  version "0.0.40"
  sha256 ""
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.40"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "30fe03844055d2feb6120abbcfaecedf58ff542fcbccc53a57c6c5cd645d9931"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "2e1cfb72833270e8100aee532085fd9e7dd09f124105f08c912af952f3873bca"
  end

  def install
    bin.install ""
  end

  test do
    assert_match version.to_s, shell_output("\\#{bin}: --version")
  end
end
