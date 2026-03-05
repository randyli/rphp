<?php
// Test union types

function processNumber(int|float $num): string {
    return "Number: " . $num;
}

echo processNumber(42);
echo processNumber(3.14);
