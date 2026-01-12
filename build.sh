#!/bin/bash

echo "Building server..."
cargo build --bin server --quiet
if [ $? -ne 0 ]; then
    echo "Server build failed!"
    exit 1
fi

echo "Building client..."
cargo build --bin client --quiet
if [ $? -ne 0 ]; then
    echo "Client build failed!"
    exit 1
fi

echo ""
echo "Both server and client built successfully!"
echo ""
echo "To run:"
echo "  Terminal 1: cargo run --bin server"
echo "  Terminal 2: cargo run --bin client"
