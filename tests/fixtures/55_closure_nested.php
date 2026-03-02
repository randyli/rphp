<?php
// Function returning a closure
function makeMultiplier($factor) {
    return function($x) use ($factor) {
        return $x * $factor;
    };
}

$triple = makeMultiplier(3);
echo $triple(5);

$double = makeMultiplier(2);
echo $double(7);

// Closure passed as argument to user function
function apply($fn, $value) {
    return $fn($value);
}

echo apply(fn($x) => $x + 100, 5);
