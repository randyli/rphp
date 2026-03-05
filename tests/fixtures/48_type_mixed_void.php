<?php
// Test mixed and void types

function doSomething(mixed $data): void {
    echo $data;
}

function getValue(): mixed {
    return 42;
}

doSomething("test");
echo getValue();
