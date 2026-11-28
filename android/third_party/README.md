# Third-party files

No prebuilt programs or libraries are kept in the tree: what the build needs comes from its
official source and is checked against the checksum its source publishes.

- **Gradle** 8.14.3 itself, installed by whoever builds (CI: `gradle/actions/setup-gradle`), from
  services.gradle.org; its SHA-256 is the one Gradle publishes there (`android/README.md`). No
  wrapper is kept: its jar would be a binary in the tree.
- **rustls-platform-verifier's Android component** (MIT OR Apache-2.0): from the Maven repository
  its project publishes on GitHub (`maven-archive` branch, `android-release-support/maven/`, as
  its README's Android setup says), and only from there, checked against
  `gradle/verification-metadata.xml` (the SHA-1 the project publishes beside the file, and the
  file's SHA-256). Its version must be the one `Cargo.lock` gives
  `rustls-platform-verifier-android` (the Gradle build checks).
- **The helper programs** (Python, ffmpeg, QuickJS), the full edition's only: from
  youtubedl-android's AARs on Maven Central, at build time, checked against
  `gradle/verification-metadata.xml`. The Play edition carries none of them.
- **7-Zip** 26.06: built from its source, the release on its author's GitHub (`ip7z/7zip`),
  pinned by the SHA-256 GitHub publishes for it (`app/build.gradle.kts`).
- **The launcher icon** (`app/src/main/res/mipmap-*`): MDM's own
  (`crates/app/assets/icons/app/mdm-256.png`), scaled to each density by
  `tools/android/icons.py`.
