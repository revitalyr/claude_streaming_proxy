#!/bin/bash

# Build script for C++ analyzer plugin
# This script compiles the C++ plugin into a shared library

set -e

echo "Building C++ Analyzer Plugin..."

# Check if clang is installed
if ! command -v clang++ &> /dev/null; then
    echo "Error: clang++ is not installed. Please install clang development tools."
    echo "On Ubuntu/Debian: sudo apt-get install clang libclang-dev"
    echo "On macOS: xcode-select --install"
    echo "On Windows: Install LLVM from https://llvm.org/"
    exit 1
fi

# Check if libclang is available
if ! ldconfig -p | grep -q libclang; then
    echo "Warning: libclang may not be installed. The plugin may not work correctly."
fi

# Create build directory
mkdir -p build
cd build

# Compile the C++ plugin
echo "Compiling cpp_analyzer_plugin.cpp..."
clang++ -shared -fPIC \
    -std=c++17 \
    -O2 \
    -Wall \
    -Wextra \
    ../cpp_analyzer_plugin.cpp \
    -lclang \
    -o libcpp_analyzer_plugin.so

# Check if compilation was successful
if [ $? -eq 0 ]; then
    echo "C++ plugin compiled successfully!"
    echo "Shared library created: build/libcpp_analyzer_plugin.so"
    
    # Create a symlink for easier access
    ln -sf build/libcpp_analyzer_plugin.so ../libcpp_analyzer_plugin.so
    
    echo "Plugin is ready to be loaded by the Rust proxy."
else
    echo "Error: Compilation failed!"
    exit 1
fi

# Display plugin information
echo ""
echo "Plugin Information:"
echo "  Name: C++ Analyzer Plugin"
echo "  Version: 1.0.0"
echo "  Library: build/libcpp_analyzer_plugin.so"
echo "  Capabilities: code_analysis, compilation, optimization"
echo ""
echo "Usage in Rust:"
echo "  unsafe {"
echo "      let mut loader = CppPluginLoader::new();"
echo "      loader.load_plugin(\"plugins/libcpp_analyzer_plugin.so\")?;"
echo "  }"
