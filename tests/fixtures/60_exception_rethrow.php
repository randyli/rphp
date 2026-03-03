<?php
function riskyFunction() {
    throw new Exception("deep error");
}

// Exception propagates across function calls
try {
    riskyFunction();
} catch (Exception $e) {
    echo $e->getMessage();
}

// Re-throw from catch block
function catchAndRethrow() {
    try {
        throw new Exception("original");
    } catch (Exception $e) {
        throw new Exception("rethrown");
    }
}

try {
    catchAndRethrow();
} catch (Exception $e) {
    echo $e->getMessage();
}
