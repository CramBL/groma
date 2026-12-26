use groma_test_util::{DEFAULT_CONFIG, TestRepository, config, files};

#[test]
fn discovers_c_and_cpp_cmake_projects_and_skips_integration_tests() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(".groma.toml", DEFAULT_CONFIG);
    files!(repository, {
        "sdk/c/CMakeLists.txt" => r"
            cmake_minimum_required(VERSION 3.21)
            project(GeoTraceC VERSION 0.7.0 LANGUAGES C)
            ",
        "sdk/c/geotrace.h" => "int gt_init(void);\n",
        "sdk/c/examples/CMakeLists.txt" => "add_executable(basic basic.c)\n",
        "sdk/c/examples/basic.c" => "int main(void) { return 0; }\n",
        "sdk/c/tests/CMakeLists.txt" => "add_executable(test_init test_init.c)\n",
        "sdk/c/tests/test_init.c" => "int main(void) { return 0; }\n",
        "sdk/cpp/CMakeLists.txt" => r"
            cmake_minimum_required(VERSION 3.21)
            project(GeoTraceCpp VERSION 0.7.0 LANGUAGES CXX)
            ",
        "sdk/cpp/include/geotrace.hpp" => "namespace gt { int init(); }\n",
        "sdk/cpp/examples/basic.cpp" => "int main() { return 0; }\n",
        "sdk/integration-tests/cmake-find-package/CMakeLists.txt" => r"
            cmake_minimum_required(VERSION 3.21)
            project(SmokeFindPackage LANGUAGES C CXX)
            ",
        "sdk/integration-tests/cmake-find-package/smoke.c" => "int main(void) { return 0; }\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "sdk/c/geotrace.h" => r"
            int gt_init(void);
            int gt_close(void);
            ",
        "sdk/c/examples/basic.c" => r"
            int main(void) {
                return 0;
            }
            ",
        "sdk/c/tests/test_init.c" => r"
            int main(void) {
                return 0;
            }
            ",
        "sdk/cpp/include/geotrace.hpp" => r"
            namespace gt {
            int init();
            int close();
            }
            ",
        "sdk/cpp/examples/basic.cpp" => r"
            int main() {
                return 0;
            }
            ",
        "sdk/integration-tests/cmake-find-package/smoke.c" => r"
            int main(void) {
                return 0;
            }
            ",
    })
    .commit("update C and C++ SDKs");

    let output = repository.dry_run_json();
    let labels = output.desired_labels();
    assert!(labels.contains(&"c:GeoTraceC".to_owned()), "{labels:?}");
    assert!(labels.contains(&"cpp:GeoTraceCpp".to_owned()), "{labels:?}");
    assert!(
        !labels
            .iter()
            .any(|label| label.contains("SmokeFindPackage")),
        "integration-tests project must not become a package label: {labels:?}"
    );

    let comment = output.comment();
    assert!(
        comment.contains("| `c:GeoTraceC` | +1 / -0 | +3 / -1 | 0 | 0 | +3 / -1 |"),
        "{comment}"
    );
    assert!(
        comment.contains("| `cpp:GeoTraceCpp` | +4 / -1 | 0 | 0 | 0 | +3 / -1 |"),
        "{comment}"
    );
    assert!(
        comment.contains("- Other: +6 / -2 examples"),
        "nested C/C++ examples should count as examples:\n{comment}"
    );
}

#[test]
fn supports_c_and_cpp_groups_and_disabling_discovery() {
    let repository = TestRepository::new(env!("CARGO_BIN_EXE_groma"));
    repository.file(
        ".groma.toml",
        config!(
            r#"
            [c]
            discover_packages = false

            [cpp]
            [[cpp.groups]]
            label = "area:sdk-cpp"
            members = ["GeoTraceCpp"]
            "#
        ),
    );
    files!(repository, {
        "sdk/c/CMakeLists.txt" => "project(GeoTraceC LANGUAGES C)\n",
        "sdk/c/lib.c" => "int a(void) { return 1; }\n",
        "sdk/cpp/CMakeLists.txt" => "project(GeoTraceCpp LANGUAGES CXX)\n",
        "sdk/cpp/lib.cpp" => "int b() { return 1; }\n",
    })
    .commit("base")
    .checkout_new_branch("feature");
    files!(repository, {
        "sdk/c/lib.c" => "int a(void) { return 2; }\n",
        "sdk/cpp/lib.cpp" => "int b() { return 2; }\n",
    })
    .commit("edit c and cpp");

    let labels = repository.dry_run_json().desired_labels();
    assert!(labels.contains(&"area:sdk-cpp".to_owned()), "{labels:?}");
    assert!(
        !labels.contains(&"cpp:GeoTraceCpp".to_owned()),
        "{labels:?}"
    );
    assert!(!labels.contains(&"c:GeoTraceC".to_owned()), "{labels:?}");
}
