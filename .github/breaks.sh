D=adapters/cockpit-screen/src
perl -0pi -e 's/get\(&place\)\.filter\(\|spoken\| spoken\.link == link\);\n            if let/get(\&place);\n            if let/' $D/server.rs; git diff
timeout 150 cargo test --locked -p cockpit-screen --lib left_on_the_screen 2>&1 | tail -20; git checkout -q -- $D
perl -0pi -e 's/lent = Some\(number\);/lent = Some(number).filter(|_| false);/' $D/screen/link.rs; git diff
timeout 150 cargo test --locked -p cockpit-screen --lib 2>&1 | tail -20
