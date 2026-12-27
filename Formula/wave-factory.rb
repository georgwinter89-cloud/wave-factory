class WaveFactory < Formula
  desc "Build Rust projects with waves of parallel Claude Code agents"
  homepage "https://github.com/georgwinter89-cloud/wave-factory"
  license any_of: ["MIT", "Apache-2.0"]
  head "https://github.com/georgwinter89-cloud/wave-factory.git", branch: "main"

  stable do
    url "https://github.com/georgwinter89-cloud/wave-factory/archive/refs/tags/v0.2.0.tar.gz"
    sha256 "627c3622fd78f58255255e379aa8957a7b892b1f6e520a44deac07053c5ab400"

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
