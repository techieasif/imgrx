#!/bin/bash

# Create output directory if it doesn't exist
mkdir -p ./output

# Set environment variables for local mode
export IMGRX_LOCAL_STORAGE=./output
export IMGRX_PORT=3000

echo "Starting imgrx in local mode..."
echo "Output directory: ./output"
echo "Server will run on: http://localhost:3000"
echo ""
echo "Example test command:"
echo 'curl "http://localhost:3000/aHR0cHM6Ly93d3cucnVzdC1sYW5nLm9yZy9zdGF0aWMvaW1hZ2VzL3J1c3QtbG9nby1ibGsuc3Zn?w=200&format=png"'
echo ""

cargo run
