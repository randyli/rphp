<?php
// Test: Property assignment and access
class Person {
    public $name;
    public $age;

    public function info() {
        echo $this->name;
        echo " ";
        echo $this->age;
    }
}

$p = new Person();
$p->name = "Bob";
$p->age = 30;
$p->info();
