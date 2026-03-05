<?php
trait Greetable {
    public function greet() {
        echo "Hello";
    }
}

class Person {
    use Greetable;
}

$p = new Person();
$p->greet();
