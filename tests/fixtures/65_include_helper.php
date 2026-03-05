<?php
function greet($name) {
    return "Hello " . $name;
}

class Greeter {
    public function greet($name) {
        return "Hi " . $name;
    }
}
