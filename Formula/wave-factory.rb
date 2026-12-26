class WaveFactory < Formula
  desc "Build Rust projects with waves of parallel Claude Code agents"
  homepage "https://github.com/georgwinter89-cloud/wave-factory"
  license any_of: ["MIT", "Apache-2.0"]
  head "https://github.com/georgwinter89-cloud/wave-factory.git", branch: "main"

  stable do
    url "https://github.com/georgwinter89-cloud/wave-factory/archive/refs/tags/v0.1.0.tar.gz"
    sha256 "c7b7372498f9d55b696d04e28a47fb3485509055b70e5c14d34bda3b7bef3949"

    depends_on :linux
  end

  livecheck do
    url :stable
    strategy :github_latest
  end

  depends_on "rust" => :build
  depends_on "git"

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/wave-factory")
    system "cargo", "install", *std_cargo_args(path: "crates/wave-viewer")
    pkgshare.install ".claude-plugin", "plugin"
  end

  def caveats
    <<~EOS
      Add the matching Claude Code plugin with:
        claude plugin marketplace add #{opt_pkgshare}
        claude plugin install wave-factory@wave-factory
      Then run /wave-factory:setup inside a Rust project.
    EOS
  end

  test do
    expected = version.head? ? /\d+\.\d+\.\d+/ : version.to_s
    assert_match expected, shell_output("#{bin}/wave-factory --version")
    assert_match expected, shell_output("#{bin}/wave-viewer --version")
  end
end
