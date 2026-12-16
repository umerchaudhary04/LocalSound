Pod::Spec.new do |s|
  s.name             = 'rust_lib_audio_ffi'
  s.version          = '0.1.0'
  s.summary          = 'Cargokit FFI plugin for LocalSound Rust core.'
  s.homepage         = 'https://github.com/localsound/localsound'
  s.license          = { :type => 'MIT' }
  s.author           = { 'LocalSound' => 'dev@localsound.local' }
  s.source           = { :path => '.' }
  s.source_files     = 'Classes/**/*'
  s.dependency 'Flutter'
  s.platform = :ios, '14.0'

  s.script_phase = {
    :name => 'Build Rust library',
    :script => 'sh "$PODS_TARGET_SRCROOT/../cargokit/build_pod.sh" ../../rust rust_lib_audio_ffi',
    :execution_position => :before_compile,
    :input_files => ['${BUILT_PRODUCTS_DIR}/cargokit_phony'],
    :output_files => ['${BUILT_PRODUCTS_DIR}/librust_lib_audio_ffi.a'],
  }
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386',
    'OTHER_LDFLAGS' => '-force_load ${BUILT_PRODUCTS_DIR}/librust_lib_audio_ffi.a',
  }
end
