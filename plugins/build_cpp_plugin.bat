@echo off
REM Build script for C++ analyzer plugin on Windows

echo Building C++ Analyzer Plugin...

REM Check if clang is installed
where clang++ >nul 2>nul
if %errorlevel% neq 0 (
    echo Error: clang++ is not found. Please install LLVM/Clang.
    echo Download from: https://llvm.org/
    pause
    exit /b 1
)

REM Create build directory
if not exist build mkdir build
cd build

REM Compile the C++ plugin
echo Compiling cpp_analyzer_plugin.cpp...
clang++ -shared -std=c++17 -O2 -Wall -Wextra ^
    ../cpp_analyzer_plugin.cpp ^
    -lclang ^
    -o cpp_analyzer_plugin.dll

REM Check if compilation was successful
if %errorlevel% equ 0 (
    echo C++ plugin compiled successfully!
    echo DLL created: build\cpp_analyzer_plugin.dll
    
    REM Create a symlink for easier access
    mklink ..\cpp_analyzer_plugin.dll build\cpp_analyzer_plugin.dll >nul 2>nul
    
    echo Plugin is ready to be loaded by the Rust proxy.
) else (
    echo Error: Compilation failed!
    pause
    exit /b 1
)

echo.
echo Plugin Information:
echo   Name: C++ Analyzer Plugin
echo   Version: 1.0.0
echo   Library: build\cpp_analyzer_plugin.dll
echo   Capabilities: code_analysis, compilation, optimization
echo.
echo Usage in Rust:
echo   unsafe {
echo       let mut loader = CppPluginLoader::new();
echo       loader.load_plugin("plugins/cpp_analyzer_plugin.dll")?;
echo   }

pause
