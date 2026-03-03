<?php
// Custom exception class extending Exception
class MyException extends Exception {
}

// Catch by parent class
try {
    throw new MyException("custom error");
} catch (Exception $e) {
    echo $e->getMessage();
}

// Catch by exact class
try {
    throw new MyException("specific");
} catch (MyException $e) {
    echo $e->getMessage();
}
