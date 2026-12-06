# Apple document regression tests

Run these against the packaged Kerotakis app on a Mac with Xcode and XcodeGen.
Use an English test login and an iPad simulator reserved for test sessions.
The tests open and replace the bench in the installed app on that test target.

```sh
tools/apple-documents/run.sh ios /path/to/simulator/Kerotakis.app IPAD_SIMULATOR_UDID
tools/apple-documents/run.sh macos /path/to/runnable/Kerotakis.app macOS
```

The iOS test uses Files and the local fixture provider. The Mac fixture uses
Launch Services to send the same document-open request as Finder to the supplied
bundle. The scripts exercise cold launch, warm open, and cancelling a bench
replacement. They check the loaded filename through Save As. The runner prints
the location of the `.xcresult` bundle.
