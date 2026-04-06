<?php

// Test named arguments with user-defined function
function greet(string $name, int $age, string $city) {
    echo $name . '-' . $age . '-' . $city;
}

// Positional args
greet('Alice', 30, 'NYC');

// Named args in different order
greet(city: 'LA', name: 'Bob', age: 25);

// Mix of positional and named
greet('Charlie', age: 35, city: 'SF');

// Test with method call
class Calculator {
    public function compute(int $a, int $b, string $op) {
        if ($op === 'add') {
            echo $a + $b;
        } else if ($op === 'mul') {
            echo $a * $b;
        } else {
            echo 'unknown';
        }
    }
}

$calc = new Calculator();
$calc->compute(b: 10, a: 5, op: 'add');
echo '|';
$calc->compute(3, op: 'mul', b: 4);
